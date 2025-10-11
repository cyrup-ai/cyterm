use serde::{Deserialize, Serialize};
use std::time::SystemTime;
use uuid::Uuid;
use vt100::Screen;

/// Status of a running job
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum JobStatus {
    /// Job is currently running
    Running,
    /// Job completed successfully
    Completed,
    /// Job failed with an error
    Failed,
    /// Job was cancelled by the user
    Cancelled,
}

impl JobStatus {
    /// Whether the job is still running
    pub fn is_running(&self) -> bool {
        matches!(self, JobStatus::Running)
    }

    /// Whether the job has completed (successfully or not)
    pub fn is_complete(&self) -> bool {
        !self.is_running()
    }
}

impl std::fmt::Display for JobStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            JobStatus::Running => write!(f, "Running"),
            JobStatus::Completed => write!(f, "Completed"),
            JobStatus::Failed => write!(f, "Failed"),
            JobStatus::Cancelled => write!(f, "Cancelled"),
        }
    }
}

/// Information about a single background job
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobInfo {
    /// Unique identifier for the job
    pub id: String,
    /// The command that was executed
    pub command: String,
    /// When the job was started
    pub start_time: SystemTime,
    /// When the job completed, if it has
    pub end_time: Option<SystemTime>,
    /// Current status of the job
    pub status: JobStatus,
    /// Output text from the job
    pub output: String,
    /// A display label for the job
    pub label: String,
    #[serde(skip)]
    pub current_screen: Option<Screen>,
}

// Manual PartialEq implementation to handle Screen which doesn't implement PartialEq
impl PartialEq for JobInfo {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
            && self.command == other.command
            && self.start_time == other.start_time
            && self.end_time == other.end_time
            && self.status == other.status
            && self.output == other.output
            && self.label == other.label
        // Ignore current_screen for comparison
    }
}

// Manually implement Eq since vt100::Screen doesn't implement Eq
impl Eq for JobInfo {}

impl JobInfo {
    /// Create a new job info for a command
    pub fn new(command: String) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            command: command.clone(),
            start_time: SystemTime::now(),
            end_time: None,
            status: JobStatus::Running,
            current_screen: None,
            output: String::new(),
            label: command,
        }
    }

    /// Mark the job as completed
    pub fn complete(&mut self, success: bool) {
        self.status = if success {
            JobStatus::Completed
        } else {
            JobStatus::Failed
        };
        self.end_time = Some(SystemTime::now());
        self.current_screen = None;
    }

    /// Mark the job as cancelled
    pub fn cancel(&mut self) {
        self.status = JobStatus::Cancelled;
        self.end_time = Some(SystemTime::now());
        self.current_screen = None;
    }
}
