use crate::types::JobInfo;
use bytes::Bytes;
use std::{
    collections::{HashMap, VecDeque},
    io,
    sync::Arc,
};
use tokio::sync::{mpsc, Mutex, RwLock};
use tracing::{debug, error, info, warn};

use crate::executor::session_config::SessionConfig;
use crate::executor::terminal::{TermSize, Terminal as CyTerminal};
use crate::message::CommandOutput;

// === OSC 133 Shell Integration Markers ===
// FinalTerm semantic prompts for shell integration (iTerm2/VSCode/WezTerm compatible)
// Specification: https://gitlab.freedesktop.org/Per_Bothner/specifications/blob/master/proposals/semantic-prompts.md
//
// Format: ESC ] 133 ; MARKER [; params] BEL
// where ESC = \x1b, BEL = \x07

/// OSC 133 ; A - Mark prompt start (shell ready for input)
/// Performs "fresh line" and indicates prompt begins
#[allow(dead_code)]
const OSC_PROMPT_START: &str = "\x1b]133;A\x07";

/// OSC 133 ; B - Mark command start (user pressed enter)
/// Indicates end of prompt and start of user command text
const OSC_CMD_START: &str = "\x1b]133;B\x07";

/// OSC 133 ; C - Mark command execution start
/// Indicates command text has ended and execution begins
const OSC_CMD_EXECUTE: &str = "\x1b]133;C\x07";

/// OSC 133 ; D - Mark command completion (prefix, followed by ;exit_code\x07)
/// Shell emits this when command finishes: e.g., "\x1b]133;D;0\x07"
/// We define this for reference but don't emit it (shell does)
#[allow(dead_code)]
const OSC_CMD_COMPLETE: &str = "\x1b]133;D";

/// Maximum job history to maintain
const MAX_JOB_HISTORY: usize = 100;

/// JobRunner manages command execution in background virtual terminals
#[derive(Clone)]
pub struct JobRunner {
    job_tx: mpsc::UnboundedSender<JobEvent>,
    jobs: Arc<RwLock<HashMap<String, JobInfo>>>,
    job_order: Arc<RwLock<VecDeque<String>>>,
    active_terminals: Arc<Mutex<HashMap<String, CyTerminal>>>,
    session_jobs: Arc<RwLock<HashMap<String, Option<String>>>>,
}

/// Events that can occur during job execution
/// Type alias for CommandOutput to maintain compatibility
pub type JobEvent = CommandOutput;

impl JobRunner {
    /// Create a new JobRunner and the receiver for job events.
    pub fn new() -> (Self, mpsc::UnboundedReceiver<JobEvent>) {
        let (job_tx, job_rx) = mpsc::unbounded_channel();
        let jobs = Arc::new(RwLock::new(HashMap::new()));
        let job_order = Arc::new(RwLock::new(VecDeque::with_capacity(MAX_JOB_HISTORY)));

        (
            Self {
                job_tx,
                jobs: jobs.clone(),
                job_order: job_order.clone(),
                active_terminals: Arc::new(Mutex::new(HashMap::new())),
                session_jobs: Arc::new(RwLock::new(HashMap::new())),
            },
            job_rx,
        )
    }

    /// Creates a new persistent session with a unique ID
    ///
    /// The session creates a long-running shell process that stays alive
    /// between commands. Unlike run_command(), which creates a new shell
    /// for each command, sessions persist and maintain state (cwd, env, etc).
    ///
    /// # Arguments
    /// * `config` - SessionConfig with full configuration (cwd, env, umask, etc.)
    ///
    /// # Returns
    /// * `Ok(session_id)` - Unique identifier for the session
    /// * `Err(io::Error)` - If terminal initialization fails
    ///
    /// # Session Lifecycle
    /// 1. Creates CyTerminal with configured size
    /// 2. Spawns shell process with full CommandBuilder configuration
    /// 3. Stores terminal in active_terminals map
    /// 4. Starts continuous monitor loop
    /// 5. Returns session_id (shell keeps running)
    ///
    /// # Monitor Loop Behavior
    /// The spawned monitor loop runs continuously until:
    /// - Session explicitly closed (removed from active_terminals)
    /// - PTY closes unexpectedly (shell crash/exit)
    ///
    /// The loop does NOT break on command completion (unlike run_command).
    /// Instead, it detects completion markers and keeps running for the next command.
    ///
    /// # Example
    /// ```rust
    /// let config = SessionConfig::default();
    /// let session_id = job_runner.create_session(config).await?;
    /// // Session now running, ready for commands
    /// // Shell at prompt, waiting for input
    /// ```
    pub async fn create_session(&self, config: SessionConfig) -> Result<String, io::Error> {
        // Generate unique session ID using UUID
        let session_id = format!("session_{}", uuid::Uuid::new_v4());
        info!(
            "Creating persistent session: {} (ID: {})",
            config.name, session_id
        );

        // Create terminal with configured size
        let terminal_size = TermSize {
            cols: config.terminal_size.0,
            rows: config.terminal_size.1,
        };
        let mut terminal = CyTerminal::new(terminal_size);

        // Build command from configuration (uses full builder API!)
        let cmd = config.to_command_builder();

        // Initialize terminal - this spawns the shell process and PTY
        // After this, the shell is running and waiting at the prompt
        terminal.init(cmd).await.map_err(|e| {
            error!(
                "Failed to initialize terminal for session {}: {}",
                session_id, e
            );
            io::Error::new(io::ErrorKind::Other, e.to_string())
        })?;

        debug!(
            "Session {} terminal initialized with full config",
            session_id
        );

        // Store in active terminals map
        // This allows other code to send commands to this session
        {
            let mut terminals = self.active_terminals.lock().await;
            terminals.insert(session_id.clone(), terminal.clone());
        }

        // Clone values for the monitor task
        let job_tx = self.job_tx.clone();
        let jobs_arc = self.jobs.clone();
        let session_jobs_arc = self.session_jobs.clone();
        let active_terminals = self.active_terminals.clone();
        let session_id_clone = session_id.clone();
        let terminal_clone = terminal.clone();

        // Start monitoring this session
        // This loop runs CONTINUOUSLY until the session is closed
        tokio::spawn(async move {
            debug!("Session {} monitor loop started", session_id_clone);

            // Track last seen completion marker to prevent duplicate events
            // Format: (marker_content, exit_code)
            let mut last_completion_marker: Option<(String, i32)> = None;

            loop {
                // Sleep to avoid busy-waiting
                tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;

                // --- Check for Session Closure (Explicit) ---
                // Session removed from map means it was explicitly closed
                {
                    let terminals = active_terminals.lock().await;
                    if !terminals.contains_key(&session_id_clone) {
                        debug!(
                            "Session {} explicitly closed, stopping monitor",
                            session_id_clone
                        );
                        break;
                    }
                }

                // --- Get Current Job for This Session ---
                let current_job_id: Option<String> = {
                    let session_jobs = session_jobs_arc.read().await;
                    session_jobs
                        .get(&session_id_clone)
                        .and_then(|opt| opt.clone())
                };

                // --- Check for Completion Marker and Emit Events ---
                if let Some(job_id) = &current_job_id {
                    // Check for command completion marker
                    if let Some(exit_code) = terminal_clone.detect_completion_marker() {
                        // Get screen contents for fingerprinting
                        let screen = terminal_clone.screen();
                        let contents = screen.as_ref().map(|s| s.contents()).unwrap_or_default();

                        // Create unique marker fingerprint to prevent duplicate events
                        let current_marker_fingerprint =
                            Self::marker_fingerprint(&contents, exit_code);

                        // Only emit event if this is a NEW completion (different from last)
                        if last_completion_marker.as_ref()
                            != Some(&(current_marker_fingerprint.clone(), exit_code))
                        {
                            debug!(
                                "Session {} job {} completed with exit code {}",
                                session_id_clone, job_id, exit_code
                            );

                            // Update tracked marker
                            last_completion_marker = Some((current_marker_fingerprint, exit_code));

                            let success = exit_code == 0;

                            // Update job status
                            {
                                let mut jobs_map = jobs_arc.write().await;
                                if let Some(job) = jobs_map.get_mut(job_id) {
                                    job.complete(success);
                                }
                            }

                            // Emit completion event
                            if let Err(e) = job_tx.send(JobEvent::Completed {
                                id: job_id.clone(),
                                success,
                            }) {
                                error!("Failed to send completion event: {}", e);
                            }

                            // Clear the current job for this session
                            {
                                let mut session_jobs = session_jobs_arc.write().await;
                                session_jobs.insert(session_id_clone.clone(), None);
                            }

                            debug!("Session {} ready for next command", session_id_clone);

                            // CRITICAL: Do NOT break loop
                            // CRITICAL: Do NOT remove from active_terminals
                            // The session stays alive for the next command
                        }
                    }

                    // Emit output events for the active job
                    if let Some(screen) = terminal_clone.screen() {
                        if let Err(e) = job_tx.send(JobEvent::Output {
                            id: job_id.clone(),
                            screen: Some(screen),
                        }) {
                            error!("Failed to send output event: {}", e);
                        }
                    }
                }

                // --- Check for PTY Closure (Exceptional) ---
                // PTY should NOT close during normal operation
                // This only happens if:
                //   - Shell crashes
                //   - User manually types 'exit'
                //   - Process killed externally
                if terminal_clone.is_pty_closed() {
                    warn!("Session {} PTY closed unexpectedly", session_id_clone);

                    // Clean up any remaining job
                    if let Some(job_id) = current_job_id {
                        let mut jobs_map = jobs_arc.write().await;
                        if let Some(job) = jobs_map.get_mut(&job_id) {
                            job.complete(false);
                        }

                        if let Err(e) = job_tx.send(JobEvent::Completed {
                            id: job_id,
                            success: false,
                        }) {
                            error!("Failed to send completion event: {}", e);
                        }
                    }

                    // Remove from active terminals
                    let mut terminals = active_terminals.lock().await;
                    terminals.remove(&session_id_clone);

                    // Exit monitor loop
                    break;
                }
            }

            debug!("Session {} monitor loop exited", session_id_clone);
        });

        info!("Session {} created and monitoring started", session_id);
        Ok(session_id)
    }

    /// Sends a command to an existing session
    ///
    /// This method reuses an existing terminal/session instead of creating a new one.
    /// The command is wrapped with OSC markers for completion detection.
    ///
    /// # Arguments
    /// * `session_id` - ID of the session to send the command to
    /// * `command` - The command string to execute
    ///
    /// # Returns
    /// * `Ok(job_id)` - The job ID for tracking this command execution
    /// * `Err(io::Error)` - If the session doesn't exist or sending fails
    ///
    /// # Flow
    /// 1. Create JobInfo and generate job_id
    /// 2. Look up the terminal for this session_id
    /// 3. Record this job as active for the session (in session_jobs)
    /// 4. Add job to jobs map and job_order queue
    /// 5. Emit JobEvent::Started
    /// 6. Wrap command with OSC markers (B, C)
    /// 7. Send to terminal
    ///
    /// # Session Monitor Responsibility
    /// The per-session monitor (created in create_session) will:
    /// - Detect the completion marker (OSC 133;D)
    /// - Look up the job_id from session_jobs
    /// - Emit JobEvent::Completed
    /// - Clear the job from session_jobs
    pub async fn send_to_session(
        &self,
        session_id: &str,
        command: String,
    ) -> Result<String, io::Error> {
        let job_info = JobInfo::new(command.clone());
        let job_id = job_info.id.clone();

        info!("Sending command to session {}: {}", session_id, command);

        // Get the terminal for this session
        let terminal = {
            let terminals = self.active_terminals.lock().await;
            terminals
                .get(session_id)
                .ok_or_else(|| {
                    io::Error::new(
                        io::ErrorKind::NotFound,
                        format!("Session {} not found", session_id),
                    )
                })?
                .clone()
        };

        // Record that this job is now active for this session
        {
            let mut session_jobs = self.session_jobs.write().await;
            session_jobs.insert(session_id.to_string(), Some(job_id.clone()));
        }

        // Add job to tracking
        {
            let mut jobs_map = self.jobs.write().await;
            let mut order_queue = self.job_order.write().await;

            order_queue.push_back(job_id.clone());

            // Enforce history limit
            while order_queue.len() > MAX_JOB_HISTORY {
                if let Some(oldest_id) = order_queue.pop_front() {
                    jobs_map.remove(&oldest_id);
                    debug!("Removed job {} from history due to limit", oldest_id);
                }
            }

            jobs_map.insert(job_id.clone(), job_info.clone());
        }

        // Emit Started event
        if let Err(e) = self.job_tx.send(JobEvent::Started(job_info)) {
            error!("Failed to send job started event: {}", e);
        }

        // Wrap command with OSC markers
        // OSC_CMD_START (133;B) marks where command begins
        // OSC_CMD_EXECUTE (133;C) marks where execution begins
        // Shell will emit OSC 133;D;[exit_code] when done
        let command_with_markers = format!("{}{}\n{}", OSC_CMD_START, command, OSC_CMD_EXECUTE);

        // Send to terminal
        terminal
            .send_input(Bytes::from(command_with_markers))
            .await
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e))?;

        Ok(job_id)
    }

    /// Resize the terminal for a specific session
    ///
    /// Updates the PTY size for the given session. This should be called when
    /// the terminal window is resized to ensure proper text wrapping and display.
    ///
    /// # Arguments
    /// * `session_id` - ID of the session to resize
    /// * `rows` - New number of rows
    /// * `cols` - New number of columns
    ///
    /// # Returns
    /// * `Ok(())` if resize succeeded
    /// * `Err(io::Error)` if session doesn't exist or resize failed
    pub async fn resize_session(
        &self,
        session_id: &str,
        rows: u16,
        cols: u16,
    ) -> Result<(), io::Error> {
        let mut terminals = self.active_terminals.lock().await;

        if let Some(terminal) = terminals.get_mut(session_id) {
            terminal
                .set_size(rows, cols)
                .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;
            Ok(())
        } else {
            Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("Session {} not found", session_id),
            ))
        }
    }

    /// Get Terminal instance for a session (needed for keyboard forwarding)
    pub async fn get_terminal(&self, session_id: &str) -> Option<CyTerminal> {
        let terminals = self.active_terminals.lock().await;
        terminals.get(session_id).cloned()
    }

    /// Cancel a running job by its ID.
    /// Returns true if the job was found and cancelled, false otherwise.
    pub async fn cancel_job(&self, job_id: &str) -> bool {
        let mut job_cancelled = false;

        // Update job status in the shared map
        {
            let mut jobs_map = self.jobs.write().await;
            if let Some(job) = jobs_map.get_mut(job_id) {
                if job.status.is_running() {
                    job.cancel(); // Update status and end_time
                    job_cancelled = true;
                    debug!("(JobRunner) Marked job {} as cancelled.", job_id);
                }
            }
        }

        // If the job was marked as cancelled, remove its active terminal and send event
        if job_cancelled {
            // Remove terminal from active map
            {
                let mut terminals = self.active_terminals.lock().await;
                if terminals.remove(job_id).is_some() {
                    debug!(
                        "(JobRunner) Removed cancelled job {} terminal from active map.",
                        job_id
                    );
                } else {
                    warn!(
                        "(JobRunner) Terminal for cancelled job {} not found in active map.",
                        job_id
                    );
                }
            }

            // Send cancellation event
            if let Err(e) = self.job_tx.send(JobEvent::Cancelled(job_id.to_string())) {
                error!(
                    "(JobRunner) Failed to send job cancellation event for {}: {}",
                    job_id, e
                );
            }
        }

        job_cancelled
    }

    /// Cancel all running jobs
    pub async fn cancel_all_jobs(&self) -> usize {
        let mut cancelled_count = 0;

        // Get IDs of all running jobs (Restore this block)
        let running_job_ids: Vec<String> = {
            let jobs_map = self.jobs.read().await;
            jobs_map
                .values()
                .filter(|job| job.status.is_running())
                .map(|job| job.id.clone())
                .collect()
        };

        // Cancel each job
        for job_id in running_job_ids {
            // Now running_job_ids is defined
            if self.cancel_job(&job_id).await {
                cancelled_count += 1;
            }
        }

        cancelled_count
    }

    /// Creates a unique fingerprint for a completion marker
    /// Uses the marker's position in output + exit code to identify unique completions
    fn marker_fingerprint(contents: &str, exit_code: i32) -> String {
        // Find the last D marker position
        if let Some(pos) = contents.rfind("\x1b]133;D") {
            format!("{}:{}", pos, exit_code)
        } else {
            // Fallback: just use exit code (less reliable)
            format!("unknown:{}", exit_code)
        }
    }
}
