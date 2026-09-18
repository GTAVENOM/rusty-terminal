pub mod policy;

pub use policy::PolicyEngine;

use crate::registry::spec::{BuiltinAction, ExecutionTarget};
use anyhow::{Context, Result};
use colored::*;
use std::io::{self, Write};
use std::path::Path;
use std::process::Command;

pub fn execute_target(target: &ExecutionTarget) -> Result<()> {
    match target {
        ExecutionTarget::Process { executable, argv } => {
            println!(
                "{}",
                format!("--- Executing: {} {} ---", executable, argv.join(" ")).bright_black()
            );

            let status = Command::new(executable)
                .args(argv)
                .stdin(std::process::Stdio::inherit())
                .stdout(std::process::Stdio::inherit())
                .stderr(std::process::Stdio::inherit())
                .status()
                .with_context(|| format!("Failed to execute process '{}'", executable))?;

            println!();
            if status.success() {
                println!("{}", "✓ Process finished successfully.".green());
            } else if let Some(code) = status.code() {
                eprintln!("{}", format!("✗ Process exited with code: {}", code).red());
            } else {
                eprintln!("{}", "✗ Process terminated by signal.".red());
            }
        }
        ExecutionTarget::Builtin(BuiltinAction::ChangeDirectory { target_path }) => {
            println!("{}", "--- Builtin: change_directory ---".bright_black());
            let path = Path::new(target_path);
            if path.exists() {
                if path.is_dir() {
                    println!("{}", "Target directory exists.".green());
                } else {
                    println!("{}", "Warning: Target path is a file, not a directory.".yellow());
                }
            } else {
                println!("{}", "Notice: Target directory does not currently exist on disk.".yellow());
            }

            println!();
            println!(
                "{}",
                "Note: A child process cannot change the working directory of your parent shell.".bold().yellow()
            );
            println!("To navigate to this directory in your shell, run:");
            println!("  {}", format!("cd \"{}\"", target_path).bright_cyan().bold());
            println!();
        }
    }

    Ok(())
}

pub fn prompt_confirmation() -> Result<bool> {
    print!("{} [y/N]: ", "Run this command?".bold());
    io::stdout().flush().context("Failed to flush stdout")?;

    let mut input = String::new();
    io::stdin()
        .read_line(&mut input)
        .context("Failed to read user input")?;

    let trimmed = input.trim().to_lowercase();
    Ok(trimmed == "y" || trimmed == "yes")
}
