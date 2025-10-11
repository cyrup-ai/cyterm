use crate::executor::JobInfo;

/// Command output message - MUST match JobEvent structure
#[derive(Clone, Debug)]
pub enum CommandOutput {
    /// Job started with JobInfo
    Started(JobInfo),
    /// Job output chunk with ID and optional screen
    Output {
        id: String,
        screen: Option<vt100::Screen>,
    },
    /// Job completed with ID and success flag
    Completed { id: String, success: bool },
    /// Job cancelled with ID
    #[allow(dead_code)]
    Cancelled(String),
}
