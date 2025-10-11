use color_eyre::Result;
use std::{
    io::{self, BufWriter, Read, Write},
    sync::atomic::{AtomicBool, Ordering},
    sync::{Arc, RwLock},
};

use bytes::Bytes;
use portable_pty::{CommandBuilder, NativePtySystem, PtySize, PtySystem};
use tokio::{
    sync::mpsc::{channel, Receiver, Sender},
    task,
};
use tracing::error;
use vt100::{Parser, Screen};

/// Represents a virtual terminal component
pub struct Terminal {
    parser: Arc<RwLock<Parser>>,
    sender: Sender<Bytes>,
    receiver: Option<Receiver<Bytes>>,
    size: TermSize,
    pty_closed: Arc<AtomicBool>,
}

impl Clone for Terminal {
    fn clone(&self) -> Self {
        Self {
            parser: self.parser.clone(),
            sender: self.sender.clone(),
            receiver: None,
            size: self.size.clone(),
            pty_closed: self.pty_closed.clone(),
        }
    }
}

/// Size information for the terminal
#[derive(Debug, Clone)]
pub struct TermSize {
    pub cols: u16,
    pub rows: u16,
}

impl Terminal {
    /// Create a new terminal with the given size
    pub fn new(size: TermSize) -> Self {
        let (tx, rx) = channel::<Bytes>(32);

        Self {
            parser: Arc::new(RwLock::new(Parser::new(size.rows, size.cols, 0))),
            sender: tx,
            receiver: Some(rx),
            size,
            pty_closed: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Check if the PTY has been detected as closed by the output reader task
    pub fn is_pty_closed(&self) -> bool {
        self.pty_closed.load(Ordering::SeqCst)
    }

    /// Initialize the terminal with a command
    pub async fn init(&mut self, cmd: CommandBuilder) -> Result<()> {
        let pty_system = NativePtySystem::default();
        let pair = pty_system
            .openpty(PtySize {
                rows: self.size.rows,
                cols: self.size.cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|e| color_eyre::eyre::eyre!("Failed to open PTY: {}", e))?;

        // Spawn child process
        task::spawn_blocking(move || {
            let mut child = match pair.slave.spawn_command(cmd) {
                Ok(child) => child,
                Err(e) => {
                    error!("Failed to spawn command in PTY: {}", e);
                    return; // Exit task on error
                }
            };
            if let Err(e) = child.wait() {
                error!("Failed to wait for PTY child process: {}", e);
                // Continue drop(pair.slave) even on wait error
            }
            drop(pair.slave);
        });

        // Create reader to get output from the terminal
        let mut reader = match pair.master.try_clone_reader() {
            // Handle this unwrap too
            Ok(reader) => reader,
            Err(e) => {
                error!("Failed to clone PTY reader: {}", e);
                return Err(color_eyre::eyre::eyre!("Failed to clone PTY reader: {}", e));
                // Return error from init
            }
        };
        let parser = self.parser.clone();
        let pty_closed_flag = self.pty_closed.clone(); // Clone Arc for the task

        // Process output from the terminal
        task::spawn_blocking(move || {
            let mut buf = [0u8; 8192];
            let mut processed_buf = Vec::new();
            loop {
                let size = match reader.read(&mut buf) {
                    Ok(size) => size,
                    Err(e) => {
                        // Check for specific errors like BrokenPipe?
                        if e.kind() == io::ErrorKind::BrokenPipe {
                            tracing::info!("PTY reader returned BrokenPipe."); // Use tracing macro
                        } else {
                            error!("Failed to read from PTY: {}", e);
                        }
                        break; // Exit loop on read error or EOF
                    }
                };

                if size == 0 {
                    break;
                }

                if size > 0 {
                    processed_buf.extend_from_slice(&buf[..size]);
                    match parser.write() {
                        // Handle potential poison error
                        Ok(mut p) => p.process(&processed_buf),
                        Err(e) => {
                            error!(
                                "Parser lock poisoned: {}. Stopping PTY output processing.",
                                e
                            );
                            break; // Exit loop if lock is poisoned
                        }
                    }
                    processed_buf.clear();
                }
            }
            // Set the flag when the loop finishes
            pty_closed_flag.store(true, Ordering::SeqCst);
            tracing::info!("PTY output processing task finished."); // Use tracing macro
        });

        // Create writer to send input to the terminal
        let mut writer = match pair.master.take_writer() {
            // Handle this unwrap
            Ok(writer) => BufWriter::new(writer),
            Err(e) => {
                error!("Failed to take PTY writer: {}", e);
                return Err(color_eyre::eyre::eyre!("Failed to take PTY writer: {}", e));
                // Return error from init
            }
        };
        let mut rx = match self.receiver.take() {
            // Added 'mut' here
            Some(rx) => rx,
            None => {
                error!("Terminal receiver already taken during init");
                return Err(color_eyre::eyre::eyre!("Receiver already taken"));
            }
        };

        // Process input to the terminal
        tokio::spawn(async move {
            while let Some(bytes) = rx.recv().await {
                if let Err(e) = writer.write_all(&bytes) {
                    error!("Failed to write to PTY: {}", e);
                    break;
                }
                if let Err(e) = writer.flush() {
                    error!("Failed to flush PTY writer: {}", e);
                    break;
                }
            }
            drop(pair.master);
        });

        Ok(())
    }

    /// Get the terminal screen
    /// Returns None if the parser lock is poisoned.
    pub fn screen(&self) -> Option<Screen> {
        match self.parser.read() {
            Ok(p) => Some(p.screen().clone()),
            Err(e) => {
                error!("Parser lock poisoned when trying to read screen: {}", e);
                None
            }
        }
    }

    /// Detects OSC 133;D completion marker in terminal output
    ///
    /// Searches for the most recent OSC 133;D sequence in the screen contents
    /// and extracts the exit code if present.
    ///
    /// Returns:
    /// - Some(exit_code) if marker detected with exit code
    /// - None if no marker found or marker has no exit code
    ///
    /// Format: \x1b]133;D;[exit_code]\x07
    /// Examples:
    ///   \x1b]133;D;0\x07 → Some(0)
    ///   \x1b]133;D;1\x07 → Some(1)
    ///   \x1b]133;D\x07 → None (no command executed)
    pub fn detect_completion_marker(&self) -> Option<i32> {
        // Get current screen contents
        let screen = self.screen()?;
        let contents = screen.contents();

        // OSC 133;D marker format
        // Start: ESC ] 133 ; D ;
        // End: BEL (\x07)
        let marker_prefix = "\x1b]133;D";
        let marker_end = "\x07";

        // Find the LAST occurrence (most recent command)
        // Using rfind() ensures we get the latest completion marker
        // even if multiple commands have completed in the session history
        let start_pos = contents.rfind(marker_prefix)?;

        // Find the BEL terminator after the marker prefix
        let remaining = &contents[start_pos..];
        let end_pos = remaining.find(marker_end)?;

        // Extract the full marker sequence
        let marker_sequence = &remaining[..end_pos];

        // Parse exit code: split by ';' and take the last element
        // Format: "\x1b]133;D" or "\x1b]133;D;0" or "\x1b]133;D;127"
        let parts: Vec<&str> = marker_sequence.split(';').collect();

        // parts[0] = "\x1b]133"
        // parts[1] = "D"
        // parts[2] = exit code (if present)

        if parts.len() >= 3 {
            // Exit code present - parse it
            parts[2].trim().parse::<i32>().ok()
        } else {
            // No exit code (empty prompt or ctrl+c)
            // For our purposes, treat as no completion
            None
        }
    }

    /// Send input bytes to the terminal
    pub async fn send_input(&self, bytes: Bytes) -> Result<()> {
        self.sender
            .send(bytes)
            .await
            .map_err(|e| color_eyre::eyre::eyre!("Failed to send input: {}", e))
    }







    /// Update the terminal size
    pub fn set_size(&mut self, rows: u16, cols: u16) -> Result<()> {
        self.size = TermSize { rows, cols };
        self.parser
            .write()
            .map_err(|e| color_eyre::eyre::eyre!("Parser lock poisoned: {}", e))?
            .set_size(rows, cols);
        Ok(())
    }
}


