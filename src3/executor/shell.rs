use tokio::process::Command;
use tracing::{error, info};

use crate::message::ExecutionContext;

/// Execute a command in the system shell and capture its output
/// 
/// This function runs the provided command args in a shell and sends
/// the output through the provided ExecutionContext
pub async fn execute_shell_command(args: Vec<&str>, job_id: String, context: ExecutionContext) {
    if args.is_empty() {
        if let Err(e) = context.send_job_output(job_id.clone(), "Empty command".to_string()) {
            error!("Failed to send job output: {}", e);
        }
        if let Err(e) = context.send_job_completed(job_id, "Failed".to_string()) {
            error!("Failed to send job completed: {}", e);
        }
        return;
    }

    // Determine the shell and options based on platform
    #[cfg(target_family = "unix")]
    let (shell, shell_args) = ("sh", vec!["-c"]);
    
    #[cfg(target_family = "windows")]
    let (shell, shell_args) = ("cmd", vec!["/C"]);
    
    // Join the args into a single command string
    let full_command = args.join(" ");
    let mut command_args = shell_args;
    command_args.push(&full_command);
    
    info!("Executing shell command: {}", full_command);
    
    // Execute the command
    match Command::new(shell).args(command_args).output().await {
        Ok(output) => {
            // Handle standard output
            if !output.stdout.is_empty() {
                match String::from_utf8(output.stdout) {
                    Ok(stdout) => {
                        if let Err(e) = context.send_job_output(job_id.clone(), stdout) {
                            error!("Failed to send job output: {}", e);
                        }
                    }
                    Err(e) => {
                        error!("Failed to parse command stdout as UTF-8: {}", e);
                        if let Err(e) = context.send_job_output(
                            job_id.clone(),
                            "Failed to parse command output as UTF-8".to_string(),
                        ) {
                            error!("Failed to send job output: {}", e);
                        }
                    }
                }
            }
            
            // Handle error output
            if !output.stderr.is_empty() {
                match String::from_utf8(output.stderr) {
                    Ok(stderr) => {
                        if let Err(e) = context.send_job_output(job_id.clone(), stderr) {
                            error!("Failed to send job error output: {}", e);
                        }
                    }
                    Err(e) => {
                        error!("Failed to parse command stderr as UTF-8: {}", e);
                        if let Err(e) = context.send_job_output(
                            job_id.clone(),
                            "Failed to parse error output as UTF-8".to_string(),
                        ) {
                            error!("Failed to send job error output: {}", e);
                        }
                    }
                }
            }
            
            // Send job completed message
            let status = if output.status.success() {
                "Success".to_string()
            } else {
                format!("Failed with exit code: {}", output.status.code().unwrap_or(-1))
            };
            
            if let Err(e) = context.send_job_completed(job_id, status) {
                error!("Failed to send job completed: {}", e);
            }
        }
        Err(e) => {
            error!("Failed to execute command: {}", e);
            if let Err(e) = context.send_job_output(
                job_id.clone(),
                format!("Failed to execute command: {}", e),
            ) {
                error!("Failed to send job output: {}", e);
            }
            if let Err(e) = context.send_job_completed(job_id, "Failed".to_string()) {
                error!("Failed to send job completed: {}", e);
            }
        }
    }
}
