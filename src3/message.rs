use color_eyre::Result;
use tokio::sync::mpsc::UnboundedSender;

/// Command execution context with various callbacks
pub struct ExecutionContext {
    /// Callback for job output
    pub output_tx: UnboundedSender<CommandOutput>,
}

/// Command output message
#[derive(Clone, Debug)]
pub enum CommandOutput {
    /// Job started message with ID, label, and command
    Started(String, String, String),

    /// Job output chunk with ID and output text
    Output(String, String),

    /// Job completed message with ID and status
    Completed(String, String),
}

impl ExecutionContext {
    /// Send job started message
    pub fn send_job_started(&self, id: String, label: String, command: String) -> Result<()> {
        self.output_tx
            .send(CommandOutput::Started(id, label, command))?;
        Ok(())
    }

    /// Send job output message
    pub fn send_job_output(&self, id: String, output: String) -> Result<()> {
        self.output_tx.send(CommandOutput::Output(id, output))?;
        Ok(())
    }

    /// Send job completed message
    pub fn send_job_completed(&self, id: String, status: String) -> Result<()> {
        self.output_tx.send(CommandOutput::Completed(id, status))?;
        Ok(())
    }

    /// Get the current job output
    /// 
    /// This is a utility function for handling error output that needs to append
    /// to existing output. Since we can't directly query output history, we use
    /// an empty string and let the caller manage the state.
    pub fn get_job_output(&self, _id: String, current_output: &mut String) -> Result<()> {
        // This is a simplified implementation that doesn't actually retrieve
        // previous output but just ensures the current_output variable is ready to use
        
        // In a more complex implementation, we might have a cache of job outputs
        // and look up the job by ID to get its current output
        
        // For now, we just make sure the current_output is initialized properly
        if current_output.is_empty() {
            *current_output = String::new();
        }
        Ok(())
    }
}
