mod cli;
mod entity;
mod executor;
mod ir;
mod ollama;
mod registry;
mod ui;
mod validation;

use clap::Parser;
use cli::Cli;
use colored::*;
use executor::{execute_target, prompt_confirmation, PolicyEngine};
use ir::ActionIR;
use ollama::{InferenceConfig, OllamaClient};
use registry::CommandRegistry;
use validation::{validate_and_process, PlaceholderGuard};
use std::io::Read;

#[tokio::main]
async fn main() {
    let args = Cli::parse();

    // Check if user provided neither -c nor -q
    if args.command.is_none() && args.question.is_none() {
        eprintln!("{}", "No action specified.".yellow().bold());
        eprintln!("Usage:");
        eprintln!("  rusty-cli -c <PROMPT>    Translate natural language into a semantic terminal action");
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

    // 2. Command Mode (-c) via Semantic Action Architecture
    if let Some(raw_cmd) = args.command {
        let raw_prompt = if raw_cmd == "-" {
            let mut buffer = String::new();
            std::io::stdin().read_to_string(&mut buffer).ok();
            buffer.trim().to_string()
        } else {
            raw_cmd
        };

        // Deterministic Entity Resolution (@path{...}, @url{...})
        let resolved = entity::parse_and_resolve_entities(&raw_prompt);

        let registry = CommandRegistry::default_registry();
        let temperature = args.temperature.unwrap_or(0.0);
        let inference_config = InferenceConfig::with_temperature(temperature);

        println!("{}", "Resolving natural language to semantic action...".dimmed());
        let (action_ir, raw_json) = match client
            .parse_action(&resolved.processed_prompt, &registry, &inference_config)
            .await
        {
            Ok(res) => res,
            Err(e) => {
                ui::print_error(&format!("{:#}", e));
                std::process::exit(1);
            }
        };

        match action_ir {
            ActionIR::Unsupported { reason } => {
                if args.verbose {
                    ui::print_diagnostic_trace(&ui::DiagnosticContext {
                        user_input: &raw_prompt,
                        entities: &resolved.entities,
                        model: &args.model,
                        host: &args.host,
                        temperature,
                        raw_json: &raw_json,
                        action_name: "unsupported",
                        validated_params: None,
                        target: None,
                    });
                }
                ui::print_unsupported(&reason);
            }
            ActionIR::Clarify { question } => {
                if args.verbose {
                    ui::print_diagnostic_trace(&ui::DiagnosticContext {
                        user_input: &raw_prompt,
                        entities: &resolved.entities,
                        model: &args.model,
                        host: &args.host,
                        temperature,
                        raw_json: &raw_json,
                        action_name: "clarify",
                        validated_params: None,
                        target: None,
                    });
                }
                ui::print_clarify(&question);
            }
            ActionIR::Execute(mut cmd_action) => {
                // Pre-validation guard: Check for ambiguous placeholder pronouns and ungrounded targets
                if let Some(issues) = PlaceholderGuard::check(&raw_prompt, &cmd_action, &resolved.entities) {
                    if args.verbose {
                        ui::print_diagnostic_trace(&ui::DiagnosticContext {
                            user_input: &raw_prompt,
                            entities: &resolved.entities,
                            model: &args.model,
                            host: &args.host,
                            temperature,
                            raw_json: &raw_json,
                            action_name: "clarify",
                            validated_params: None,
                            target: None,
                        });
                    }
                    let questions: Vec<String> = issues.iter().map(|i| i.question.clone()).collect();
                    ui::print_clarify(&questions.join("\n  "));

                    // Interactive clarification: allow user to provide missing information in-terminal
                    let mut all_resolved = true;
                    for issue in &issues {
                        let prompt_label = format!("Enter value for '{}' (or press Enter to cancel):", issue.parameter);
                        if let Some(user_input) = ui::prompt_clarification_input(&prompt_label) {
                            let resolved_val = entity::parse_and_resolve_entities(&user_input).processed_prompt;
                            cmd_action.parameters.insert(issue.parameter.clone(), ir::SemanticValue::String(resolved_val));
                        } else {
                            all_resolved = false;
                            break;
                        }
                    }

                    if !all_resolved {
                        return;
                    }

                    // Re-check after user input
                    if let Some(new_issues) = PlaceholderGuard::check(&raw_prompt, &cmd_action, &resolved.entities) {
                        let new_questions: Vec<String> = new_issues.iter().map(|i| i.question.clone()).collect();
                        ui::print_clarify(&new_questions.join("\n  "));
                        return;
                    }
                }

                let spec = match registry.get(cmd_action.command) {
                    Some(s) => s,
                    None => {
                        ui::print_error(&format!("Action '{}' is not registered in system", cmd_action.command));
                        std::process::exit(1);
                    }
                };

                // Pipeline: Validate -> Apply Defaults -> Resolve Paths
                let validated_params = match validate_and_process(&registry, &cmd_action) {
                    Ok(params) => params,
                    Err(e) => {
                        ui::print_error(&format!("Validation failed: {}", e));
                        std::process::exit(1);
                    }
                };

                // Pipeline: Build argv via CommandBuilder
                let builder = spec.builder();
                let target = match builder.build_execution_target(&validated_params) {
                    Ok(t) => t,
                    Err(e) => {
                        ui::print_error(&format!("Argument building failed: {}", e));
                        std::process::exit(1);
                    }
                };

                // Diagnostic Logging if -v is enabled
                if args.verbose {
                    ui::print_diagnostic_trace(&ui::DiagnosticContext {
                        user_input: &raw_prompt,
                        entities: &resolved.entities,
                        model: &args.model,
                        host: &args.host,
                        temperature,
                        raw_json: &raw_json,
                        action_name: cmd_action.command.as_str(),
                        validated_params: Some(&validated_params),
                        target: Some(&target),
                    });
                }

                // Display structured Action Card
                ui::print_action_card(
                    &cmd_action,
                    &spec.capabilities(),
                    &validated_params,
                    &target,
                );

                // Pipeline: Policy check (check if capability requires confirmation)
                if PolicyEngine::requires_confirmation(&spec.capabilities(), args.execute) {
                    match prompt_confirmation() {
                        Ok(true) => {}
                        Ok(false) => {
                            println!("{}", "Execution skipped.".yellow());
                            return;
                        }
                        Err(e) => {
                            ui::print_error(&format!("Confirmation input error: {:#}", e));
                            std::process::exit(1);
                        }
                    }
                }

                // Pipeline: Execute Target (direct process or builtin)
                if let Err(e) = execute_target(&target) {
                    ui::print_error(&format!("Execution failed: {:#}", e));
                    std::process::exit(1);
                }
            }
        }
    }
}
