mod cli;
mod commands;
mod ollama;
mod runner;
mod ui;

use clap::Parser;
use cli::Cli;
use commands::validator::{normalize_command, validate_command};
use commands::CommandType;
use ollama::OllamaClient;
use colored::*;

#[tokio::main]
async fn main() {
    let args = Cli::parse();

    // Check if user provided neither -c nor -q
    if args.command.is_none() && args.question.is_none() {
        eprintln!("{}", "No action specified.".yellow().bold());
        eprintln!("Usage:");
        eprintln!("  rusty-cli -c <PROMPT>    Translate natural language into a bash command");
        eprintln!("  rusty-cli -q <QUERY>     Ask a question about bash commands or flags");
        eprintln!();
        eprintln!("Run 'rusty-cli --help' for more details.");
        std::process::exit(1);
    }

    let client = OllamaClient::new(args.host.clone(), args.model.clone());

    // 1. Question Mode (-q)
    if let Some(query) = args.question {
        if args.detailed {
            println!(
                "{}",
                "Generating detailed response... (this might take a couple of seconds)".dimmed()
            );
            match client.ask_question(&query, true).await {
                Ok(answer) => {
                    ui::print_question_answer(&query, &answer, true);
                }
                Err(e) => {
                    ui::print_error(&format!("{:#}", e));
                    std::process::exit(1);
                }
            }
        } else {
            println!("{}", "Thinking...".dimmed());
            let brief_answer = match client.ask_question(&query, false).await {
                Ok(ans) => ans,
                Err(e) => {
                    ui::print_error(&format!("{:#}", e));
                    std::process::exit(1);
                }
            };

            ui::print_question_answer(&query, &brief_answer, false);

            // Ask if user wants a detailed response
            print!("{} [y/N]: ", "Would you like a detailed explanation?".bold());
            use std::io::{self, Write};
            io::stdout().flush().ok();

            let mut input = String::new();
            if io::stdin().read_line(&mut input).is_ok() {
                let trimmed = input.trim().to_lowercase();
                if trimmed == "y" || trimmed == "yes" {
                    println!(
                        "{}",
                        "Generating detailed response... (this might take a couple of seconds)".dimmed()
                    );
                    match client.ask_question(&query, true).await {
                        Ok(detailed_answer) => {
                            ui::print_question_answer(&query, &detailed_answer, true);
                        }
                        Err(e) => {
                            ui::print_error(&format!("{:#}", e));
                            std::process::exit(1);
                        }
                    }
                }
            }
        }
        return;
    }

    // 2. Command Mode (-c)
    if let Some(prompt) = args.command {
        println!("{}", "Translating prompt to bash command...".dimmed());
        let response = match client.translate_command(&prompt).await {
            Ok(resp) => resp,
            Err(e) => {
                ui::print_error(&format!("{:#}", e));
                std::process::exit(1);
            }
        };

        // Normalize command (ensures it starts with base command)
        let full_command = normalize_command(&response.base_command, &response.command);

        // Validate command against GenericCommand enum and disallowed list
        let generic_cmd = match validate_command(&response.base_command, &full_command) {
            Ok(cmd) => cmd,
            Err(e) => {
                ui::print_error(&format!("{}", e));
                std::process::exit(1);
            }
        };

        let cmd_type = generic_cmd.command_type();
        let is_write = cmd_type == CommandType::Write;

        // Print command details to stdout
        ui::print_command_card(
            &response.base_command,
            &full_command,
            &response.explanation,
            is_write,
        );

        // Handle execution (auto for read, confirm or -x for write)
        if let Err(e) = runner::handle_execution(&full_command, cmd_type, args.execute) {
            ui::print_error(&format!("Execution failed: {:#}", e));
            std::process::exit(1);
        }
    }
}
