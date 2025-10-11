use tokio::sync::mpsc;
use tracing::info;
use uuid::Uuid;

use crate::message::{CommandOutput, ExecutionContext};
use super::shell::execute_shell_command;

/// Execute a command and send output back via the provided channel
pub async fn execute_command(
    command: String,
    output_tx: mpsc::UnboundedSender<CommandOutput>,
) {
    let job_id = Uuid::new_v4().to_string();
    let label = format!("Command: {}", command);
    
    info!("Executing command: {} (job_id: {})", command, job_id);
    
    // Send started message
    if let Err(e) = output_tx.send(CommandOutput::Started(
        job_id.clone(),
        label,
        command.clone(),
    )) {
        eprintln!("Failed to send started message: {}", e);
        return;
    }
    
    // Create execution context
    let context = ExecutionContext {
        output_tx: output_tx.clone(),
    };
    
    // Split the command string into arguments
    let args: Vec<&str> = command.split_whitespace().collect();
    if args.is_empty() {
        let error_msg = "Empty command";
        if let Err(e) = output_tx.send(CommandOutput::Output(job_id.clone(), error_msg.to_string())) {
            eprintln!("Failed to send output message: {}", e);
        }
        if let Err(e) = output_tx.send(CommandOutput::Completed(job_id, "Failed".to_string())) {
            eprintln!("Failed to send completed message: {}", e);
        }
        return;
    }
    
    // Execute the command in the system shell
    execute_shell_command(args, job_id.clone(), context).await;
}
