//! Executor module that handles running shell commands
//!
//! This module provides functionality for executing commands in a shell environment
//! and capturing their output. It's designed to work with both Unix-like systems
//! and Windows, with special handling for preserving ANSI color output.

pub mod command;
pub mod output;
pub mod shell;

// Re-export the main functionality needed by other modules
pub use command::execute_command;
