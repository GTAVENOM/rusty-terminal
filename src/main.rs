mod cli;
mod config;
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
use config::RustyConfig;
use executor::{
    execute_target, prompt_confirmation, prompt_passcode_authentication, PolicyEngine, RiskLevel,
};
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

    // 0a. System-wide Installation (--install)
    if args.install {
        install_system_wide();
        return;
    }

    // 0b. Automatic Shell Completion Installation (--install-completions)
    if args.install_completions {
        install_completions();
        return;
    }

    // 0c. Initialize default configuration file (--init-config)
    if args.init_config {
        match RustyConfig::init_default_config() {
            Ok(path) => {
                println!("{}", format!("✓ Configuration file initialized at: {}", path.display()).green().bold());
            }
            Err(e) => {
                ui::print_error(&format!("Failed to initialize config file: {}", e));
                std::process::exit(1);
            }
        }
        return;
    }

    let config = RustyConfig::load();

    // 0d. Show current active configuration (--show-config)
    if args.show_config {
        let path = RustyConfig::find_config_file()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "Defaults (no config file found on disk)".to_string());
        println!("{}", format!("Active Configuration Source: {}", path).cyan().bold());
        println!("{}", "--------------------------------------------------".dimmed());
        match toml::to_string_pretty(&config) {
            Ok(dump) => println!("{}", dump),
            Err(e) => eprintln!("Error formatting config: {}", e),
        }
        return;
    }

    let effective_host = args.host.clone().unwrap_or_else(|| config.model.endpoint.clone());
    let effective_model = args.model.clone().unwrap_or_else(|| config.model.default.clone());
    let client = OllamaClient::new(effective_host, effective_model);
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

    // 1b. Explain Mode (-e, --explain, or positional 'explain ...')
    let explain_command = if let Some(ref exp_cmd) = args.explain {
        Some(exp_cmd.clone())
    } else if !args.prompt_args.is_empty() && args.prompt_args[0] == "explain" {
        Some(args.prompt_args[1..].join(" "))
    } else {
        None
    };

    if let Some(target_prompt) = explain_command {
        let trimmed = target_prompt.trim();
        if trimmed.is_empty() {
            println!("{}", "Usage: rusty-cli explain <command or prompt>".yellow());
            println!("{}", "Example: rusty-cli explain \"find all rust files larger than 1MB\"".dimmed());
            return;
        }
        let expanded = config.resolve_alias(trimmed).unwrap_or_else(|| trimmed.to_string());
        process_explain_prompt(expanded.trim(), &client, &args, &registry, &config).await;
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
        let trimmed = raw_prompt.trim();

        // Check for aliases in command mode
        let expanded = config.resolve_alias(trimmed).unwrap_or_else(|| trimmed.to_string());
        let effective_prompt = expanded.trim();

        let shell_cmd = if effective_prompt.starts_with('!') {
            Some(effective_prompt[1..].trim())
        } else if effective_prompt.starts_with("$ ") {
            Some(effective_prompt[2..].trim())
        } else {
            None
        };

        if let Some(cmd) = shell_cmd {
            if cmd.is_empty() {
                println!("{}", "Usage: !<command> to execute shell command directly (e.g. !git status)".yellow());
            } else {
                execute_shell_passthrough(cmd, config.repl.show_timings);
            }
            return;
        }

        process_command_prompt(effective_prompt, &client, &args, &registry, &config).await;
        return;
    }

    // 3. Interactive Shell Session (if -i is passed, or if run without args in a TTY)
    if args.interactive || std::io::stdin().is_terminal() {
        run_interactive_session(&client, &args, &registry, &config).await;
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
    config: &RustyConfig,
) {
    println!("{}", "=========================================================".cyan().bold());
    println!("{}", "           Rusty Terminal Interactive Shell              ".cyan().bold());
    println!("{}", "=========================================================".cyan().bold());
    println!("{}", "Type a natural language instruction or shell question.".dimmed());
    println!("{}", "Prefix with '!' to execute direct shell commands (e.g. !git status).".dimmed());
    println!("{}", "Prefix with 'explain' to break down a command or flags without executing.".dimmed());
    println!("{}", "Press TAB for completions, and → (Right Arrow) to accept ghost suggestions.".dimmed());
    println!("{}", "Type 'exit', 'quit', or press Ctrl+D to exit.".dimmed());
    println!();

    let mut rl = match ui::create_editor(false) {
        Ok(editor) => editor,
        Err(e) => {
            ui::print_error(&format!("Failed to initialize line editor: {}", e));
            return;
        }
    };

    let history_path = ui::get_history_path();
    if let Some(ref path) = history_path {
        let _ = rl.load_history(path);
    }

    loop {
        let (raw_prompt, styled_prompt) = ui::get_prompt_parts(&config.repl.prompt_style);
        let readline = rl.readline(&(raw_prompt.as_str(), styled_prompt.as_str()));
        match readline {
            Ok(line) => {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                if trimmed == "exit" || trimmed == "quit" {
                    println!("{}", "Goodbye!".cyan());
                    break;
                }
                if trimmed == "clear" {
                    print!("\x1B[2J\x1B[1;1H");
                    std::io::stdout().flush().ok();
                    continue;
                }

                rl.add_history_entry(trimmed).ok();
                if let Some(ref path) = history_path {
                    let _ = rl.save_history(path);
                }
                if trimmed == "help" {
                    println!();
                    println!("{}", "Available Capabilities:".bold());
                    for spec in registry.all_specs() {
                        println!("  {} - {}", spec.command().as_str().cyan().bold(), spec.description().dimmed());
                    }
                    println!();
                    println!("Special Syntax:");
                    println!("  {}   - Explicit filesystem path target", "@path{...}".yellow());
                    println!("  {}   - Direct shell passthrough (bypasses LLM, e.g. !git status, !cargo test)", "!<cmd>".yellow());
                    println!("  {}     - Inline auto-suggestion acceptance from history", "→ (Right)".yellow());
                    println!("  {} - Explain a prompt, command, or flags without executing", "explain <cmd>".yellow());
                    if !config.aliases.is_empty() {
                        println!();
                        println!("Configured Aliases:");
                        for (alias_key, alias_val) in &config.aliases {
                            println!("  {} -> {}", alias_key.cyan().bold(), alias_val.dimmed());
                        }
                    }
                    println!();
                    continue;
                }

                // Alias expansion
                let expanded_str = if let Some(target) = config.resolve_alias(trimmed) {
                    println!(
                        "{}",
                        format!("↳ Alias '{}' -> '{}'", trimmed.yellow(), target.cyan()).dimmed()
                    );
                    target
                } else {
                    trimmed.to_string()
                };

                let effective_trimmed = expanded_str.trim();

                // Explain mode in REPL
                if effective_trimmed == "explain"
                    || effective_trimmed.starts_with("explain ")
                    || effective_trimmed.starts_with("explain:")
                {
                    let target = if effective_trimmed == "explain" {
                        ""
                    } else {
                        effective_trimmed
                            .strip_prefix("explain:")
                            .unwrap_or_else(|| effective_trimmed.strip_prefix("explain").unwrap())
                            .trim()
                    };
                    if target.is_empty() {
                        println!("{}", "Usage: explain <command or prompt>".yellow());
                        println!("{}", "Example: explain list all rust files sorted by size".dimmed());
                        println!();
                        continue;
                    }
                    let target_expanded = config.resolve_alias(target).unwrap_or_else(|| target.to_string());
                    process_explain_prompt(target_expanded.trim(), client, args, registry, config).await;
                    println!();
                    continue;
                }

                // Direct Shell Passthrough (!<command> or $ <command>)
                let shell_cmd = if effective_trimmed.starts_with('!') {
                    Some(effective_trimmed[1..].trim())
                } else if effective_trimmed.starts_with("$ ") {
                    Some(effective_trimmed[2..].trim())
                } else {
                    None
                };

                if let Some(cmd) = shell_cmd {
                    if cmd.is_empty() {
                        println!("{}", "Usage: !<command> to execute shell command directly (e.g. !git status)".yellow());
                    } else {
                        execute_shell_passthrough(cmd, config.repl.show_timings);
                    }
                    println!();
                    continue;
                }

                process_command_prompt(effective_trimmed, client, args, registry, config).await;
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

/// Executes a direct shell command bypassing LLM translation.
fn execute_shell_passthrough(cmd_str: &str, show_timings: bool) {
    let trimmed = cmd_str.trim();

    // Built-in 'cd' handling in REPL to update working directory immediately
    if trimmed == "cd" {
        if let Ok(home) = std::env::var("HOME") {
            if let Err(e) = std::env::set_current_dir(&home) {
                eprintln!("{}", format!("✗ cd failed: {}", e).red());
            } else {
                println!("{}", format!("✓ Directory changed to: {}", home).green());
            }
        }
        return;
    } else if let Some(target) = trimmed.strip_prefix("cd ") {
        let raw_target = target.trim().trim_matches('"').trim_matches('\'');
        let expanded = if raw_target == "~" {
            std::env::var("HOME").unwrap_or_else(|_| "~".to_string())
        } else if let Some(stripped) = raw_target.strip_prefix("~/") {
            if let Ok(home) = std::env::var("HOME") {
                format!("{}/{}", home, stripped)
            } else {
                raw_target.to_string()
            }
        } else {
            raw_target.to_string()
        };

        let target_path = std::path::Path::new(&expanded);
        if let Err(e) = std::env::set_current_dir(target_path) {
            eprintln!("{}", format!("✗ cd failed: {}", e).red());
        } else if let Ok(cwd) = std::env::current_dir() {
            println!("{}", format!("✓ Directory changed to: {}", cwd.display()).green());
        }
        return;
    }

    let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".to_string());
    println!("{}", format!("--- Shell: {} ---", cmd_str).bright_black());

    let exec_start = std::time::Instant::now();
    match std::process::Command::new(&shell)
        .arg("-c")
        .arg(cmd_str)
        .stdin(std::process::Stdio::inherit())
        .stdout(std::process::Stdio::inherit())
        .stderr(std::process::Stdio::inherit())
        .status()
    {
        Ok(status) => {
            let exec_duration = exec_start.elapsed();
            println!();
            let badge = if show_timings {
                format!(" {}", ui::format_timing_badge(None, Some(exec_duration)))
            } else {
                String::new()
            };

            if status.success() {
                println!("{}{}", "✓ Shell process finished successfully.".green(), badge);
            } else if let Some(code) = status.code() {
                eprintln!("{}{}", format!("✗ Shell process exited with code: {}", code).red(), badge);
            } else {
                eprintln!("{}{}", "✗ Shell process terminated by signal.".red(), badge);
            }
        }
        Err(e) => {
            ui::print_error(&format!("Failed to execute shell command '{}': {:#}", cmd_str, e));
        }
    }
}

/// Executes a natural language prompt through the full semantic transformation pipeline.
async fn process_command_prompt(
    raw_prompt: &str,
    client: &OllamaClient,
    args: &Cli,
    registry: &CommandRegistry,
    config: &RustyConfig,
) {
    // Deterministic Entity Resolution (@path{...}, @url{...})
    let resolved = entity::parse_and_resolve_entities(raw_prompt);

    let temperature = args.temperature.or(config.model.temperature).unwrap_or(0.0);
    let inference_config = InferenceConfig::with_temperature(temperature);

    let effective_model = args.model.as_deref().unwrap_or(&config.model.default);
    let effective_host = args.host.as_deref().unwrap_or(&config.model.endpoint);

    let llm_start = std::time::Instant::now();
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
    let llm_duration = llm_start.elapsed();

    let action_ir = match action_ir {
        ActionIR::Unsupported { ref reason } => {
            let lower_prompt = raw_prompt.to_lowercase();
            let is_mkdir_quoted = (lower_prompt.contains("create a directory")
                || lower_prompt.contains("make a directory")
                || lower_prompt.contains("create directory")
                || lower_prompt.contains("make folder")
                || lower_prompt.contains("create folder"))
                && (raw_prompt.contains('"') || raw_prompt.contains('\''));

            if is_mkdir_quoted && (reason.contains("shell operator") || reason.contains("&&") || reason.contains("chained")) {
                let start_quote = raw_prompt.find('"').or_else(|| raw_prompt.find('\''));
                let end_quote = raw_prompt.rfind('"').or_else(|| raw_prompt.rfind('\''));
                if let (Some(s), Some(e)) = (start_quote, end_quote) {
                    if s < e {
                        let quoted_name = &raw_prompt[s + 1..e];
                        let mut params = std::collections::HashMap::new();
                        let path = if lower_prompt.contains("inside @path{.}") || lower_prompt.contains("in @path{.}") || lower_prompt.contains("inside .") {
                            format!("./{}", quoted_name)
                        } else {
                            quoted_name.to_string()
                        };
                        params.insert("path".to_string(), ir::SemanticValue::String(path));
                        params.insert("parents".to_string(), ir::SemanticValue::Boolean(false));
                        ActionIR::Execute(ir::CommandAction {
                            command: registry::SupportedCommand::Mkdir,
                            parameters: params,
                        })
                    } else {
                        action_ir
                    }
                } else {
                    action_ir
                }
            } else {
                action_ir
            }
        }
        other => other,
    };

    match action_ir {
        ActionIR::Unsupported { reason } => {
            if args.verbose {
                ui::print_diagnostic_trace(&ui::DiagnosticContext {
                    user_input: raw_prompt,
                    entities: &resolved.entities,
                    model: effective_model,
                    host: effective_host,
                    temperature,
                    raw_json: &raw_json,
                    action_name: "unsupported",
                    validated_params: None,
                    target: None,
                });
            }
            ui::print_unsupported(&reason);
            if config.repl.show_timings {
                println!("{}", ui::format_timing_badge(Some(llm_duration), None));
            }
        }
        ActionIR::Clarify { question } => {
            if args.verbose {
                ui::print_diagnostic_trace(&ui::DiagnosticContext {
                    user_input: raw_prompt,
                    entities: &resolved.entities,
                    model: effective_model,
                    host: effective_host,
                    temperature,
                    raw_json: &raw_json,
                    action_name: "clarify",
                    validated_params: None,
                    target: None,
                });
            }
            ui::print_clarify(&question);
            if config.repl.show_timings {
                println!("{}", ui::format_timing_badge(Some(llm_duration), None));
            }
        }
        ActionIR::Execute(mut cmd_action) => {
            // Contextual post-LLM refinement: fixes LLM negation blindness and command misclassifications
            validation::normalize_semantic_action(raw_prompt, &mut cmd_action);

            // Pre-validation guard: Check for ambiguous placeholder pronouns and ungrounded targets
            if let Some(issues) = PlaceholderGuard::check(raw_prompt, &cmd_action, &resolved.entities) {
                if args.verbose {
                    ui::print_diagnostic_trace(&ui::DiagnosticContext {
                        user_input: raw_prompt,
                        entities: &resolved.entities,
                        model: effective_model,
                        host: effective_host,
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
                    model: effective_model,
                    host: effective_host,
                    temperature,
                    raw_json: &raw_json,
                    action_name: cmd_action.command.as_str(),
                    validated_params: Some(&validated_params),
                    target: Some(&target),
                });
            }

            let capabilities = spec.dynamic_capabilities(&validated_params);

            // Display structured Action Card
            ui::print_action_card(
                &cmd_action,
                &capabilities,
                &validated_params,
                &target,
            );

            // Pipeline: Policy check (capabilities + path sensitivity)
            let effective_execute = args.execute || config.repl.auto_confirm;
            let policy_decision = PolicyEngine::evaluate(
                &capabilities,
                &validated_params,
                effective_execute,
            );

            if args.dry_run {
                println!("{}", "Dry run complete — execution skipped.".yellow());
                if config.repl.show_timings {
                    println!("{}", ui::format_timing_badge(Some(llm_duration), None));
                }
                return;
            }

            match policy_decision.risk_level {
                RiskLevel::Safe => {
                    // Safe operations (e.g. read-only local search) execute directly
                }
                RiskLevel::StandardMutation => {
                    // Standard mutating operations (e.g. mkdir, copy) require [y/N] confirmation
                    if !effective_execute {
                        match prompt_confirmation() {
                            Ok(true) => {}
                            Ok(false) => {
                                println!("{}", "Execution skipped.".yellow());
                                if config.repl.show_timings {
                                    println!("{}", ui::format_timing_badge(Some(llm_duration), None));
                                }
                                return;
                            }
                            Err(e) => {
                                ui::print_error(&format!("Confirmation input error: {:#}", e));
                                return;
                            }
                        }
                    }
                }
                RiskLevel::HighRisk => {
                    // High risk operations (root '/', system paths, destructive commands)
                    // require explicit passcode verification (like sudo).
                    // In non-interactive headless mode (e.g. CI runner), allow --execute to bypass.
                    let bypass_headless = effective_execute && !std::io::stdin().is_terminal();
                    if !bypass_headless {
                        let banner = policy_decision
                            .format_security_banner()
                            .unwrap_or_else(|| "High-risk operation detected.".to_string());

                        match prompt_passcode_authentication(&banner) {
                            Ok(true) => {
                                println!(
                                    "{}",
                                    "✓ Passcode verified. Proceeding with execution...".green().bold()
                                );
                            }
                            Ok(false) => {
                                println!(
                                    "{}",
                                    "✗ Authentication failed or cancelled. Execution aborted.".red().bold()
                                );
                                if config.repl.show_timings {
                                    println!("{}", ui::format_timing_badge(Some(llm_duration), None));
                                }
                                return;
                            }
                            Err(e) => {
                                ui::print_error(&format!("Authentication error: {:#}", e));
                                return;
                            }
                        }
                    }
                }
            }

            // Pipeline: Execute Target (direct process or builtin)
            let effective_no_pager = args.no_pager || !config.repl.pager;
            let exec_start = std::time::Instant::now();
            let exec_result = execute_target(&target, effective_no_pager);
            let exec_duration = exec_start.elapsed();

            if let Err(e) = exec_result {
                ui::print_error(&format!("Execution failed: {:#}", e));
            }

            if config.repl.show_timings {
                println!("{}", ui::format_timing_badge(Some(llm_duration), Some(exec_duration)));
            }
        }
    }
}

/// Explains a natural language prompt or shell command.
/// For registered commands, outputs a Command Explanation Card, safety risk assessment, and prompts to execute.
/// For arbitrary or non-registered commands (e.g. tar, awk), asks Ollama for an in-depth breakdown.
async fn process_explain_prompt(
    raw_prompt: &str,
    client: &OllamaClient,
    args: &Cli,
    registry: &CommandRegistry,
    config: &RustyConfig,
) {
    if raw_prompt.trim().is_empty() {
        println!("{}", "Please provide a command or prompt to explain. Usage: explain <prompt>".yellow());
        return;
    }

    // Deterministic Entity Resolution (@path{...}, @url{...})
    let resolved = entity::parse_and_resolve_entities(raw_prompt);

    let temperature = args.temperature.or(config.model.temperature).unwrap_or(0.0);
    let inference_config = InferenceConfig::with_temperature(temperature);

    let effective_model = args.model.as_deref().unwrap_or(&config.model.default);
    let effective_host = args.host.as_deref().unwrap_or(&config.model.endpoint);

    let llm_start = std::time::Instant::now();
    println!("{}", "Analyzing command and generating explanation...".dimmed());

    let parse_res = client
        .parse_action(&resolved.processed_prompt, registry, &inference_config)
        .await;

    let llm_duration = llm_start.elapsed();

    let (mut action_ir, raw_json) = match parse_res {
        Ok((action, json)) => (action, json),
        Err(e) => {
            ui::print_error(&format!("{:#}", e));
            return;
        }
    };

    // Refinement fallback for quoted mkdir syntax
    action_ir = match action_ir {
        ActionIR::Unsupported { ref reason } => {
            let lower_prompt = raw_prompt.to_lowercase();
            let is_mkdir_quoted = (lower_prompt.contains("create a directory")
                || lower_prompt.contains("make a directory")
                || lower_prompt.contains("create directory")
                || lower_prompt.contains("make folder")
                || lower_prompt.contains("create folder"))
                && (raw_prompt.contains('"') || raw_prompt.contains('\''));

            if is_mkdir_quoted && (reason.contains("shell operator") || reason.contains("&&") || reason.contains("chained")) {
                let start_quote = raw_prompt.find('"').or_else(|| raw_prompt.find('\''));
                let end_quote = raw_prompt.rfind('"').or_else(|| raw_prompt.rfind('\''));
                if let (Some(s), Some(e)) = (start_quote, end_quote) {
                    if s < e {
                        let quoted_name = &raw_prompt[s + 1..e];
                        let mut params = std::collections::HashMap::new();
                        let path = if lower_prompt.contains("inside @path{.}") || lower_prompt.contains("in @path{.}") || lower_prompt.contains("inside .") {
                            format!("./{}", quoted_name)
                        } else {
                            quoted_name.to_string()
                        };
                        params.insert("path".to_string(), ir::SemanticValue::String(path));
                        params.insert("parents".to_string(), ir::SemanticValue::Boolean(false));
                        ActionIR::Execute(ir::CommandAction {
                            command: registry::SupportedCommand::Mkdir,
                            parameters: params,
                        })
                    } else {
                        action_ir
                    }
                } else {
                    action_ir
                }
            } else {
                action_ir
            }
        }
        other => other,
    };

    match action_ir {
        ActionIR::Execute(mut cmd_action) => {
            validation::normalize_semantic_action(raw_prompt, &mut cmd_action);

            let spec = match registry.get(cmd_action.command) {
                Some(s) => s,
                None => {
                    ui::print_error(&format!("Action '{}' is not registered in system", cmd_action.command));
                    return;
                }
            };

            let validated_params = match validate_and_process(registry, &cmd_action) {
                Ok(params) => params,
                Err(e) => {
                    ui::print_error(&format!("Validation failed: {}", e));
                    return;
                }
            };

            let builder = spec.builder();
            let target = match builder.build_execution_target(&validated_params) {
                Ok(t) => t,
                Err(e) => {
                    ui::print_error(&format!("Argument building failed: {}", e));
                    return;
                }
            };

            if args.verbose {
                ui::print_diagnostic_trace(&ui::DiagnosticContext {
                    user_input: raw_prompt,
                    entities: &resolved.entities,
                    model: effective_model,
                    host: effective_host,
                    temperature,
                    raw_json: &raw_json,
                    action_name: cmd_action.command.as_str(),
                    validated_params: Some(&validated_params),
                    target: Some(&target),
                });
            }

            let capabilities = spec.dynamic_capabilities(&validated_params);
            let policy_decision = PolicyEngine::evaluate(
                &capabilities,
                &validated_params,
                false,
            );

            // Display Explanation Card
            ui::print_explanation_card(
                &cmd_action,
                spec,
                &capabilities,
                &validated_params,
                &target,
                &policy_decision.risk_level,
            );

            if config.repl.show_timings {
                println!("{}", ui::format_timing_badge(Some(llm_duration), None));
            }

            if args.dry_run {
                println!("{}", "Dry run complete — execution skipped.".yellow());
                return;
            }

            // Prompt user: Run this command now? [y/N]
            match prompt_confirmation() {
                Ok(true) => {
                    if policy_decision.risk_level == RiskLevel::HighRisk {
                        let banner = policy_decision
                            .format_security_banner()
                            .unwrap_or_else(|| "High-risk operation detected.".to_string());

                        match prompt_passcode_authentication(&banner) {
                            Ok(true) => {
                                println!(
                                    "{}",
                                    "✓ Passcode verified. Proceeding with execution...".green().bold()
                                );
                            }
                            Ok(false) => {
                                println!(
                                    "{}",
                                    "✗ Authentication failed or cancelled. Execution aborted.".red().bold()
                                );
                                return;
                            }
                            Err(e) => {
                                ui::print_error(&format!("Authentication error: {:#}", e));
                                return;
                            }
                        }
                    }

                    let effective_no_pager = args.no_pager || !config.repl.pager;
                    let exec_start = std::time::Instant::now();
                    let exec_result = execute_target(&target, effective_no_pager);
                    let exec_duration = exec_start.elapsed();

                    if let Err(e) = exec_result {
                        ui::print_error(&format!("Execution failed: {:#}", e));
                    }

                    if config.repl.show_timings {
                        println!("{}", ui::format_timing_badge(Some(llm_duration), Some(exec_duration)));
                    }
                }
                Ok(false) => {
                    println!("{}", "Execution skipped.".yellow());
                }
                Err(e) => {
                    ui::print_error(&format!("Confirmation input error: {:#}", e));
                }
            }
        }
        _ => {
            println!("{}", "Explaining general command using AI model...".dimmed());
            let query = format!(
                "Explain what the following command does, breaking down each flag, option, and argument, and describing any safety risks:\n\n```bash\n{}\n```",
                raw_prompt
            );
            match client.ask_question(&query, true).await {
                Ok(explanation) => {
                    ui::print_question_answer(raw_prompt, &explanation, true);
                    if config.repl.show_timings {
                        let total_duration = llm_start.elapsed();
                        println!("{}", ui::format_timing_badge(Some(total_duration), None));
                    }
                }
                Err(e) => {
                    ui::print_error(&format!("Failed to generate explanation: {:#}", e));
                }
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

/// Compiles the latest release binary and installs it system-wide to ~/.cargo/bin (or ~/.local/bin) along with shell completions.
fn install_system_wide() {
    println!("{}", "=========================================================".cyan().bold());
    println!("{}", "        Rusty Terminal — System-wide Installer           ".cyan().bold());
    println!("{}", "=========================================================".cyan().bold());
    println!();

    let home_dir = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    let cargo_bin = format!("{}/.cargo/bin", home_dir.trim_end_matches('/'));
    let local_bin = format!("{}/.local/bin", home_dir.trim_end_matches('/'));

    let target_dir = if std::path::Path::new(&cargo_bin).exists() {
        cargo_bin
    } else if std::path::Path::new(&local_bin).exists() {
        local_bin
    } else {
        std::fs::create_dir_all(&cargo_bin).ok();
        cargo_bin
    };

    let target_bin = format!("{}/rusty-cli", target_dir);

    // 1. Build release binary if cargo is available
    println!("{}", "🔨 Compiling latest release binary...".dimmed());
    let build_status = std::process::Command::new("cargo")
        .args(["build", "--release"])
        .status();

    let binary_source = match build_status {
        Ok(status) if status.success() => {
            println!("{} Release build finished successfully.", "✓".green().bold());
            let release_path = std::path::PathBuf::from("target/release/rusty-cli");
            if release_path.exists() {
                Some(release_path)
            } else if let Ok(current_exe) = std::env::current_exe() {
                Some(current_exe)
            } else {
                None
            }
        }
        _ => {
            if let Ok(current_exe) = std::env::current_exe() {
                println!("{}", "Notice: Using current executable for installation.".yellow());
                Some(current_exe)
            } else {
                None
            }
        }
    };

    let Some(source_path) = binary_source else {
        ui::print_error("Failed to locate or compile rusty-cli binary for installation.");
        return;
    };

    // 2. Copy binary to target directory
    println!("{}", format!("📦 Installing binary to {}...", target_bin).dimmed());
    if let Err(e) = std::fs::copy(&source_path, &target_bin) {
        ui::print_error(&format!("Failed to copy binary to '{}': {}", target_bin, e));
        return;
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(metadata) = std::fs::metadata(&target_bin) {
            let mut perms = metadata.permissions();
            perms.set_mode(0o755);
            std::fs::set_permissions(&target_bin, perms).ok();
        }
    }

    println!("{} Installed binary to {}", "✓".green().bold(), target_bin.cyan().bold());
    println!();

    // 3. Automatically install shell completions as well!
    println!("{}", "🐚 Installing shell tab completions...".dimmed());
    install_completions();

    // 4. Check if target_dir is in PATH
    let path_var = std::env::var("PATH").unwrap_or_default();
    let in_path = path_var.split(':').any(|p| p == target_dir);

    println!();
    println!("{}", "=========================================================".cyan().bold());
    println!("{} rusty-cli installed successfully!", "🎉".green().bold());
    println!("{}", "=========================================================".cyan().bold());
    if in_path {
        println!("{} '{}' is in your PATH.", "✓".green().bold(), target_dir.cyan());
        println!("You can now run '{}' from any directory or terminal session!", "rusty-cli".green().bold());
    } else {
        println!("{}", format!("⚠️  Notice: '{}' is not currently in your PATH.", target_dir).yellow().bold());
        println!("To run 'rusty-cli' from anywhere, add this to your ~/.zshrc or ~/.bashrc:");
        println!("  {}", format!("export PATH=\"{}:$PATH\"", target_dir).yellow().bold());
    }
    println!();
}
