pub mod pager;
pub mod policy;

#[allow(unused_imports)]
pub use pager::Pager;
#[allow(unused_imports)]
pub use policy::{PolicyDecision, PolicyEngine, PolicyReason, RiskLevel};

use crate::registry::spec::{BuiltinAction, ExecutionTarget};
use anyhow::{Context, Result};
use colored::*;
use std::io::{self, IsTerminal, Write};
use std::path::Path;
use std::process::Command;

pub fn execute_target(target: &ExecutionTarget, no_pager: bool) -> Result<()> {
    match target {
        ExecutionTarget::Process { executable, argv } => {
            println!(
                "{}",
                format!("--- Executing: {} {} ---", executable, argv.join(" ")).bright_black()
            );

            let is_tty = io::stdout().is_terminal();
            let pager = Pager::new(!no_pager);

            let status = if !no_pager && is_tty {
                let output = Command::new(executable)
                    .args(argv)
                    .stdin(std::process::Stdio::inherit())
                    .stdout(std::process::Stdio::piped())
                    .stderr(std::process::Stdio::inherit())
                    .output()
                    .with_context(|| format!("Failed to execute process '{}'", executable))?;

                pager.display(&output.stdout)?;
                output.status
            } else {
                Command::new(executable)
                    .args(argv)
                    .stdin(std::process::Stdio::inherit())
                    .stdout(std::process::Stdio::inherit())
                    .stderr(std::process::Stdio::inherit())
                    .status()
                    .with_context(|| format!("Failed to execute process '{}'", executable))?
            };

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
                    match std::env::set_current_dir(path) {
                        Ok(_) => {
                            println!("{}", format!("✓ Current directory changed to: {}", path.display()).green());
                        }
                        Err(e) => {
                            eprintln!("{}", format!("✗ Failed to change directory: {}", e).red());
                        }
                    }
                } else {
                    println!("{}", "Warning: Target path is a file, not a directory.".yellow());
                }
            } else {
                println!("{}", "Notice: Target directory does not currently exist on disk.".yellow());
            }

            println!();
            println!(
                "{}",
                "Note: A child process cannot change the working directory of your external parent shell.".dimmed()
            );
            println!("To navigate to this directory in your external shell, run:");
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

pub fn prompt_passcode_authentication(reason_banner: &str) -> Result<bool> {
    eprintln!();
    eprintln!("{}", reason_banner);
    eprintln!(
        "{}",
        "🔒 Passcode verification (like sudo) is required to authorize this operation.".bold().yellow()
    );
    eprintln!();

    // 1. Invalidate any cached credentials to ensure fresh authentication for this specific high-risk command
    let _ = Command::new("sudo").arg("-k").status();

    // 2. Run sudo -v inheriting terminal stdio for PAM / Touch ID authentication
    let status = Command::new("sudo")
        .arg("-v")
        .stdin(std::process::Stdio::inherit())
        .stdout(std::process::Stdio::inherit())
        .stderr(std::process::Stdio::inherit())
        .status();

    match status {
        Ok(s) => {
            println!();
            Ok(s.success())
        }
        Err(e) => {
            eprintln!();
            Err(anyhow::anyhow!(
                "Failed to invoke system 'sudo' utility for passcode verification: {}",
                e
            ))
        }
    }
}
