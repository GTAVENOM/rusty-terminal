use crate::commands::CommandType;
use anyhow::{Context, Result};
use colored::*;
use std::io::{self, Write};
use std::process::Command;

pub fn handle_execution(
    command_str: &str,
    cmd_type: CommandType,
    force_execute: bool,
) -> Result<()> {
    match cmd_type {
        CommandType::Read => {
            println!("{}", "--- Executing command (Read/Safe) ---".bright_black());
            execute_shell(command_str)?;
        }
        CommandType::Write => {
            if force_execute {
                println!(
                    "{}",
                    "--- Executing command (-x flag provided) ---".bright_black()
                );
                execute_shell(command_str)?;
            } else {
                print!("{} [y/N]: ", "Run this command?".bold());
                io::stdout().flush().context("Failed to flush stdout")?;

                let mut input = String::new();
                io::stdin()
                    .read_line(&mut input)
                    .context("Failed to read user input")?;

                let trimmed = input.trim().to_lowercase();
                if trimmed == "y" || trimmed == "yes" {
                    println!("{}", "--- Executing command ---".bright_black());
                    execute_shell(command_str)?;
                } else {
                    println!("{}", "Execution skipped.".yellow());
                }
            }
        }
    }
    Ok(())
}

fn execute_shell(command_str: &str) -> Result<()> {
    let status = Command::new("sh")
        .arg("-c")
        .arg(command_str)
        .stdin(std::process::Stdio::inherit())
        .stdout(std::process::Stdio::inherit())
        .stderr(std::process::Stdio::inherit())
        .status()
        .with_context(|| format!("Failed to execute command: {}", command_str))?;

    println!();
    if status.success() {
        println!("{}", "✓ Command finished successfully.".green());
    } else {
        if let Some(code) = status.code() {
            eprintln!("{}", format!("✗ Command exited with code: {}", code).red());
        } else {
            eprintln!("{}", "✗ Command terminated by signal.".red());
        }
    }

    Ok(())
}
