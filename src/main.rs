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
use std::io::{IsTerminal, Read, Write};

#[tokio::main]
async fn main() {
    let args = Cli::parse();

    // 0. Shell Completion Generation (--completions <SHELL>)
    if let Some(shell) = args.completions {
        match shell {
            clap_complete::Shell::Zsh => {
                print!("{}", include_str!("../completions/_rusty-cli"));
            }
            clap_complete::Shell::Bash => {
                print!("{}", include_str!("../completions/rusty-cli.bash"));
            }
            other => {
                use clap::CommandFactory;
                let mut cmd = Cli::command();
                clap_complete::generate(other, &mut cmd, "rusty-cli", &mut std::io::stdout());
            }
        }
        return;
    }

    // 0b. Automatic Shell Completion Installation (--install-completions)
    if args.install_completions {
        install_completions();
        return;
    }

    let client = OllamaClient::new(args.host.clone(), args.model.clone());
    let registry = CommandRegistry::default_registry();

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
            std::io::stdout().flush().ok();

            let mut input = String::new();
            if std::io::stdin().read_line(&mut input).is_ok() {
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

    // 2. Command Mode: via -c <PROMPT> or positional arguments
    let raw_command = if let Some(ref raw_cmd) = args.command {
        if raw_cmd == "-" {
            let mut buffer = String::new();
            std::io::stdin().read_to_string(&mut buffer).ok();
            Some(buffer.trim().to_string())
        } else {
            Some(raw_cmd.clone())
        }
    } else if !args.prompt_args.is_empty() {
        Some(args.prompt_args.join(" "))
    } else {
        None
    };

    if let Some(raw_prompt) = raw_command {
        process_command_prompt(&raw_prompt, &client, &args, &registry).await;
        return;
    }

    // 3. Interactive Shell Session (if -i is passed, or if run without args in a TTY)
    if args.interactive || std::io::stdin().is_terminal() {
        run_interactive_session(&client, &args, &registry).await;
        return;
    }

    // 4. Non-interactive fallback when no command or question is given
    eprintln!("{}", "No action specified.".yellow().bold());
    eprintln!("Usage:");
    eprintln!("  rusty-cli -c <PROMPT>    Translate natural language into a semantic terminal action");
    eprintln!("  rusty-cli -q <QUERY>     Ask a question about bash commands or flags");
    eprintln!("  rusty-cli -i             Launch interactive shell session with tab completion");
    eprintln!();
    eprintln!("Run 'rusty-cli --help' for more details.");
    std::process::exit(1);
}

/// Runs the interactive REPL shell with tab completion for @path{} and file paths.
async fn run_interactive_session(
    client: &OllamaClient,
    args: &Cli,
    registry: &CommandRegistry,
) {
    println!("{}", "=========================================================".cyan().bold());
    println!("{}", "           Rusty Terminal Interactive Shell              ".cyan().bold());
    println!("{}", "=========================================================".cyan().bold());
    println!("{}", "Type a natural language instruction or shell question.".dimmed());
    println!("{}", "Press TAB to auto-complete @path{} and filesystem paths.".dimmed());
    println!("{}", "Type 'exit', 'quit', or press Ctrl+D to exit.".dimmed());
    println!();

    let mut rl = match ui::create_editor(false) {
        Ok(editor) => editor,
        Err(e) => {
            ui::print_error(&format!("Failed to initialize line editor: {}", e));
            return;
        }
    };

    loop {
        let readline = rl.readline(&format!("{} ", "rusty>".green().bold()));
        match readline {
            Ok(line) => {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                rl.add_history_entry(trimmed).ok();

                if trimmed == "exit" || trimmed == "quit" {
                    println!("{}", "Goodbye!".cyan());
                    break;
                }
                if trimmed == "clear" {
                    print!("\x1B[2J\x1B[1;1H");
                    std::io::stdout().flush().ok();
                    continue;
                }
                if trimmed == "help" {
                    println!();
                    println!("{}", "Available Capabilities:".bold());
                    for spec in registry.all_specs() {
                        println!("  {} - {}", spec.command().as_str().cyan().bold(), spec.description().dimmed());
                    }
                    println!();
                    println!("Special Syntax:");
                    println!("  {} - Explicit filesystem path target", "@path{...}".yellow());
                    println!();
                    continue;
                }

                process_command_prompt(trimmed, client, args, registry).await;
                println!();
            }
            Err(rustyline::error::ReadlineError::Interrupted) => {
                println!("{}", "^C".dimmed());
                continue;
            }
            Err(rustyline::error::ReadlineError::Eof) => {
                println!();
                break;
            }
            Err(err) => {
                ui::print_error(&format!("Readline error: {}", err));
                break;
            }
        }
    }
}

/// Executes a natural language prompt through the full semantic transformation pipeline.
async fn process_command_prompt(
    raw_prompt: &str,
    client: &OllamaClient,
    args: &Cli,
    registry: &CommandRegistry,
) {
    // Deterministic Entity Resolution (@path{...}, @url{...})
    let resolved = entity::parse_and_resolve_entities(raw_prompt);

    let temperature = args.temperature.unwrap_or(0.0);
    let inference_config = InferenceConfig::with_temperature(temperature);

    println!("{}", "Resolving natural language to semantic action...".dimmed());
    let (action_ir, raw_json) = match client
        .parse_action(&resolved.processed_prompt, registry, &inference_config)
        .await
    {
        Ok(res) => res,
        Err(e) => {
            ui::print_error(&format!("{:#}", e));
            return;
        }
    };

    match action_ir {
        ActionIR::Unsupported { reason } => {
            if args.verbose {
                ui::print_diagnostic_trace(&ui::DiagnosticContext {
                    user_input: raw_prompt,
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
                    user_input: raw_prompt,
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
            if let Some(issues) = PlaceholderGuard::check(raw_prompt, &cmd_action, &resolved.entities) {
                if args.verbose {
                    ui::print_diagnostic_trace(&ui::DiagnosticContext {
                        user_input: raw_prompt,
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
                if let Some(new_issues) = PlaceholderGuard::check(raw_prompt, &cmd_action, &resolved.entities) {
                    let new_questions: Vec<String> = new_issues.iter().map(|i| i.question.clone()).collect();
                    ui::print_clarify(&new_questions.join("\n  "));
                    return;
                }
            }

            let spec = match registry.get(cmd_action.command) {
                Some(s) => s,
                None => {
                    ui::print_error(&format!("Action '{}' is not registered in system", cmd_action.command));
                    return;
                }
            };

            // Pipeline: Validate -> Apply Defaults -> Resolve Paths
            let validated_params = match validate_and_process(registry, &cmd_action) {
                Ok(params) => params,
                Err(e) => {
                    ui::print_error(&format!("Validation failed: {}", e));
                    return;
                }
            };

            // Pipeline: Build argv via CommandBuilder
            let builder = spec.builder();
            let target = match builder.build_execution_target(&validated_params) {
                Ok(t) => t,
                Err(e) => {
                    ui::print_error(&format!("Argument building failed: {}", e));
                    return;
                }
            };

            // Diagnostic Logging if -v is enabled
            if args.verbose {
                ui::print_diagnostic_trace(&ui::DiagnosticContext {
                    user_input: raw_prompt,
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
                        return;
                    }
                }
            }

            // Pipeline: Execute Target (direct process or builtin)
            if let Err(e) = execute_target(&target) {
                ui::print_error(&format!("Execution failed: {:#}", e));
            }
        }
    }
}

/// Automatically installs shell completion for the current shell (zsh or bash).
fn install_completions() {
    let shell_path = std::env::var("SHELL").unwrap_or_default();
    let home_dir = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());

    if shell_path.ends_with("zsh") {
        let comp_dir = format!("{}/.zsh/completions", home_dir.trim_end_matches('/'));
        let comp_file = format!("{}/_rusty-cli", comp_dir);

        if let Err(e) = std::fs::create_dir_all(&comp_dir) {
            ui::print_error(&format!("Failed to create completion directory '{}': {}", comp_dir, e));
            return;
        }

        let zsh_script = include_str!("../completions/_rusty-cli");
        if let Err(e) = std::fs::write(&comp_file, zsh_script) {
            ui::print_error(&format!("Failed to write completion file '{}': {}", comp_file, e));
            return;
        }

        // Check if ~/.zshrc needs fpath configuration
        let zshrc_path = format!("{}/.zshrc", home_dir.trim_end_matches('/'));
        let mut zshrc_content = std::fs::read_to_string(&zshrc_path).unwrap_or_default();
        if !zshrc_content.contains(".zsh/completions") {
            let config_snippet = "\n# rusty-cli tab completion\nfpath=(~/.zsh/completions $fpath)\nautoload -Uz compinit && compinit\n";
            zshrc_content.push_str(config_snippet);
            if let Err(e) = std::fs::write(&zshrc_path, &zshrc_content) {
                ui::print_error(&format!("Failed to update ~/.zshrc: {}", e));
                return;
            }
            println!("{} Updated ~/.zshrc with fpath configuration", "✓".green().bold());
        }

        println!("{} Installed Zsh completion script to {}", "✓".green().bold(), comp_file.cyan());
        println!();
        println!("{}", "To activate completions in your current shell session, run:".bold());
        println!("  {}", "rm -f ~/.zcompdump* && compinit".yellow().bold());
        println!("  {}", "source ~/.zshrc".yellow().bold());
        println!();
    } else if shell_path.ends_with("bash") {
        let bash_comp_dir = format!("{}/.local/share/bash-completion/completions", home_dir.trim_end_matches('/'));
        std::fs::create_dir_all(&bash_comp_dir).ok();
        let comp_file = format!("{}/rusty-cli", bash_comp_dir);
        let bash_script = include_str!("../completions/rusty-cli.bash");
        if let Err(e) = std::fs::write(&comp_file, bash_script) {
            ui::print_error(&format!("Failed to write completion file '{}': {}", comp_file, e));
            return;
        }

        println!("{} Installed Bash completion script to {}", "✓".green().bold(), comp_file.cyan());
        println!();
        println!("{}", "To activate completions in your current shell session, run:".bold());
        println!("  {}", format!("source {}", comp_file).yellow().bold());
        println!();
    } else {
        println!("{}", "Unsupported shell for automatic installation.".yellow());
        println!("Generate scripts with: rusty-cli --completions <SHELL>");
    }
}
