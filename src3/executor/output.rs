use std::io::{self, Write};
use tracing::{error, warn};

use crate::message::ExecutionContext;

/// Handle standard output from a command
///
/// This function processes the standard output from a command and sends it
/// to the appropriate output channel via the ExecutionContext
pub fn handle_output(
    job_id: &str,
    output: &[u8],
    context: &ExecutionContext,
    current_output: &mut String,
) -> io::Result<()> {
    // Convert output bytes to a string
    match std::str::from_utf8(output) {
        Ok(output_str) => {
            // Add to the current accumulated output
            current_output.push_str(output_str);
            
            // Send job output
            if let Err(e) = context.send_job_output(job_id.to_string(), output_str.to_string()) {
                error!("Failed to send job output: {}", e);
            }
            
            // Flush stdout to ensure output is written immediately
            std::io::stdout().flush()?;
            
            Ok(())
        }
        Err(e) => {
            warn!("Invalid UTF-8 in command output: {}", e);
            // Try to salvage what we can
            let output_str = String::from_utf8_lossy(output).to_string();
            current_output.push_str(&output_str);
            
            if let Err(e) = context.send_job_output(job_id.to_string(), output_str) {
                error!("Failed to send job output with invalid UTF-8: {}", e);
            }
            
            Ok(())
        }
    }
}

/// Handle error output from a command
///
/// This function processes the error output from a command and sends it
/// to the appropriate output channel via the ExecutionContext
pub fn handle_error_output(
    job_id: &str, 
    error_output: &[u8], 
    context: &ExecutionContext,
    current_output: &mut String,
) -> io::Result<()> {
    // Convert error output bytes to a string
    match std::str::from_utf8(error_output) {
        Ok(error_str) => {
            // Add to the current accumulated output
            current_output.push_str(error_str);
            
            // Send job output (error output is also sent as regular output)
            if let Err(e) = context.send_job_output(job_id.to_string(), error_str.to_string()) {
                error!("Failed to send job error output: {}", e);
            }
            
            // Flush stderr to ensure output is written immediately
            std::io::stderr().flush()?;
            
            Ok(())
        }
        Err(e) => {
            warn!("Invalid UTF-8 in command error output: {}", e);
            // Try to salvage what we can
            let error_str = String::from_utf8_lossy(error_output).to_string();
            current_output.push_str(&error_str);
            
            if let Err(e) = context.send_job_output(job_id.to_string(), error_str) {
                error!("Failed to send job error output with invalid UTF-8: {}", e);
            }
            
            Ok(())
        }
    }
}
