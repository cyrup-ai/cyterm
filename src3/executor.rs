use std::process::Stdio;
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    process::Command,
    sync::mpsc,
};
use tracing::{error, info};
use uuid::Uuid;

use crate::message::CommandOutput;

/// Execute a command asynchronously and send output through the channel
pub async fn execute_command(command: String, tx: mpsc::UnboundedSender<CommandOutput>) {
    let id = Uuid::new_v4().to_string();
    let label = format!("Command: {}", command);
    
    // Send started message
    if let Err(e) = tx.send(CommandOutput::Started(id.clone(), label, command.clone())) {
        error!("Failed to send command started message: {}", e);
        return;
    }
    
    // Parse the command string
    let mut parts = command.split_whitespace();
    let program = parts.next().unwrap_or("").to_string();
    let args: Vec<&str> = parts.collect();
    
    if program.is_empty() {
        if let Err(e) = tx.send(CommandOutput::Completed(id, "Error: Empty command".to_string())) {
            error!("Failed to send command completed message: {}", e);
        }
        return;
    }
    
    // Start the command process
    let mut child = match Command::new(&program)
        .args(&args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn() {
            Ok(child) => child,
            Err(err) => {
                let error_msg = format!("Error: Failed to execute command: {}", err);
                if let Err(e) = tx.send(CommandOutput::Completed(id, error_msg)) {
                    error!("Failed to send command error message: {}", e);
                }
                return;
            }
        };
    
    // Capture stdout
    let stdout = match child.stdout.take() {
        Some(stdout) => stdout,
        None => {
            if let Err(e) = tx.send(CommandOutput::Completed(id, "Error: Failed to capture stdout".to_string())) {
                error!("Failed to send stdout error message: {}", e);
            }
            return;
        }
    };
    
    // Capture stderr
    let stderr = match child.stderr.take() {
        Some(stderr) => stderr,
        None => {
            if let Err(e) = tx.send(CommandOutput::Completed(id, "Error: Failed to capture stderr".to_string())) {
                error!("Failed to send stderr error message: {}", e);
            }
            return;
        }
    };
    
    // Create readers for stdout and stderr
