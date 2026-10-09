pub mod completion;

use crate::ir::value::SemanticValue;
use crate::ir::CommandAction;
use crate::registry::capability::CapabilitySet;
use crate::registry::spec::ExecutionTarget;
use colored::*;
use std::collections::HashMap;
use termimad::{crossterm::style::Color, MadSkin};

/// Builds and returns a tailored terminal skin for formatting markdown responses.
pub fn get_terminal_skin() -> MadSkin {
    let mut skin = MadSkin::default();
    skin.set_headers_fg(Color::Yellow);
    skin.headers[0].set_fg(Color::Magenta);
    skin.headers[1].set_fg(Color::Cyan);
    skin.headers[2].set_fg(Color::Yellow);
    skin.bold.set_fg(Color::White);
    skin.inline_code.set_fg(Color::Cyan);
    skin.code_block.set_fg(Color::Green);
    skin.bullet.set_fg(Color::Cyan);
    skin
}

/// Renders markdown text directly to stdout using terminal escape sequences.
pub fn render_markdown(text: &str) {
    let skin = get_terminal_skin();
    skin.print_text(text.trim());
}

pub fn print_action_card(
    action: &CommandAction,
    capabilities: &CapabilitySet,
    parameters: &HashMap<String, SemanticValue>,
    target: &ExecutionTarget,
) {
    let cap_names: Vec<&str> = capabilities.iter().map(|c| c.name()).collect();
    let badge = if capabilities.requires_confirmation() {
        format!("[{}]", cap_names.join(", ").to_uppercase()).yellow().bold()
    } else {
        format!("[{}]", cap_names.join(", ").to_uppercase()).green().bold()
    };

    println!();
    println!("{}  {}", "Semantic Action:".bold(), action.command.as_str().cyan().bold());
    println!("{}  {}", "Capabilities:   ".bold(), badge);
    println!();
    println!("{}", "Semantic Parameters:".bold());
    for (k, v) in parameters {
        println!("  {}: {}", k.cyan(), v.to_display_string().bright_white());
    }
    println!();
    println!("{}", "Built Execution Target:".bold());
    match target {
        ExecutionTarget::Process { executable, argv } => {
            let formatted_args: Vec<String> = argv
                .iter()
                .map(|a| {
                    if a.contains(' ') || a.is_empty() {
                        format!("\"{}\"", a)
                    } else {
                        a.clone()
                    }
                })
                .collect();
            println!("  {} {}", executable.bright_cyan().bold(), formatted_args.join(" ").bright_yellow());
        }
        ExecutionTarget::Builtin(crate::registry::spec::BuiltinAction::ChangeDirectory { target_path }) => {
            println!("  {} \"{}\"", "builtin cd ->".bright_cyan().bold(), target_path.bright_yellow());
        }
    }
    println!();
}

pub fn print_explanation_card(
    action: &CommandAction,
    spec: &dyn crate::registry::spec::CommandSpec,
    _capabilities: &CapabilitySet,
    parameters: &HashMap<String, SemanticValue>,
    target: &ExecutionTarget,
    risk_level: &crate::executor::policy::RiskLevel,
) {
    println!();
    println!("{}", "=============================================================".cyan().bold());
    println!("{}", "                     COMMAND EXPLANATION                     ".cyan().bold());
    println!("{}", "=============================================================".cyan().bold());
    println!();

    println!("{}", "Command to Run:".bold());
    match target {
        ExecutionTarget::Process { executable, argv } => {
            let formatted_args: Vec<String> = argv
                .iter()
                .map(|a| {
                    if a.contains(' ') || a.is_empty() {
                        format!("\"{}\"", a)
                    } else {
                        a.clone()
                    }
                })
                .collect();
            println!("  {} {}", executable.bright_cyan().bold(), formatted_args.join(" ").bright_yellow());
        }
        ExecutionTarget::Builtin(crate::registry::spec::BuiltinAction::ChangeDirectory { target_path }) => {
            println!("  {} \"{}\"", "builtin cd ->".bright_cyan().bold(), target_path.bright_yellow());
        }
    }
    println!();

    println!("{}: {}", "Action Capability".bold(), action.command.as_str().cyan().bold());
    println!("  {}", spec.description().dimmed());
    println!();

    println!("{}", "Parameter & Flag Breakdown:".bold());
    let spec_params = spec.parameters();
    for (param_name, val) in parameters {
        let desc = spec_params
            .iter()
            .find(|p| p.name == param_name.as_str())
            .map(|p| p.description)
            .unwrap_or("");
        println!(
            "  • {:<14} = {:<16} {}",
            param_name.cyan().bold(),
            val.to_display_string().bright_yellow(),
            desc.dimmed()
        );
    }
    println!();

    println!("{}", "Safety Assessment:".bold());
    match risk_level {
        crate::executor::policy::RiskLevel::Safe => {
            println!("  • Risk Level:     {}", "[SAFE]".green().bold());
            println!("  • Effect:         {}", "Read-only operation (no filesystem modifications)".dimmed());
        }
        crate::executor::policy::RiskLevel::StandardMutation => {
            println!("  • Risk Level:     {}", "[STANDARD MUTATION]".yellow().bold());
            println!("  • Effect:         {}", "Modifies filesystem targets (create, copy, or move)".dimmed());
        }
        crate::executor::policy::RiskLevel::HighRisk => {
            println!("  • Risk Level:     {}", "[HIGH RISK]".red().bold());
            println!("  • Effect:         {}", "Sensitive system paths or destructive operation (requires verification)".dimmed());
        }
    }

    println!();
    println!("{}", "=============================================================".cyan().bold());
    println!();
}

pub fn print_unsupported(reason: &str) {
    println!();
    println!("{}", "=== Action Not Supported ===".red().bold());
    println!();
    println!("  {}", reason);
    println!();
}

pub fn print_clarify(question: &str) {
    println!();
    println!("{}", "=== Clarification Needed ===".yellow().bold());
    println!();
    println!("  {}", question.bright_white().bold());
    println!();
}

/// Returns the path to the persistent REPL history file (~/.rusty_history).
pub fn get_history_path() -> Option<std::path::PathBuf> {
    std::env::var("HOME")
        .ok()
        .map(|h| std::path::PathBuf::from(h).join(".rusty_history"))
}

/// Inspects current working directory and ancestors for a `.git` repository,
/// returning the active branch name or short commit hash.
pub fn get_git_branch() -> Option<String> {
    let mut current = std::env::current_dir().ok()?;
    loop {
        let git_dir = current.join(".git");
        if git_dir.is_dir() {
            let head_file = git_dir.join("HEAD");
            if let Ok(content) = std::fs::read_to_string(head_file) {
                let trimmed = content.trim();
                if let Some(branch) = trimmed.strip_prefix("ref: refs/heads/") {
                    return Some(branch.to_string());
                } else if trimmed.len() >= 7 {
                    return Some(trimmed[..7].to_string());
                }
            }
            return None;
        } else if git_dir.is_file() {
            // Worktree or submodule pointing to gitdir: <path>
            if let Ok(content) = std::fs::read_to_string(git_dir) {
                if let Some(gitdir_rel) = content.trim().strip_prefix("gitdir:") {
                    let gitdir_path = current.join(gitdir_rel.trim());
                    let head_file = gitdir_path.join("HEAD");
                    if let Ok(head_content) = std::fs::read_to_string(head_file) {
                        let trimmed = head_content.trim();
                        if let Some(branch) = trimmed.strip_prefix("ref: refs/heads/") {
                            return Some(branch.to_string());
                        } else if trimmed.len() >= 7 {
                            return Some(trimmed[..7].to_string());
                        }
                    }
                }
            }
            return None;
        }

        if !current.pop() {
            break;
        }
    }
    None
}

/// Generates a dynamic, colorized prompt pair `(raw, styled)` reflecting the active CWD and Git branch.
/// Respects configured prompt_style: "git_cwd" (default), "cwd", or "minimal".
/// Rustyline uses `raw` for accurate column calculations / line-wrapping and `styled` for ANSI terminal output.
pub fn get_prompt_parts(prompt_style: &str) -> (String, String) {
    if prompt_style == "minimal" {
        return (
            "rusty> ".to_string(),
            format!("{} ", "rusty>".green().bold()),
        );
    }

    let cwd = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
    let home = std::env::var("HOME").ok().map(std::path::PathBuf::from);

    let display_path = if let Some(ref home_path) = home {
        if let Ok(suffix) = cwd.strip_prefix(home_path) {
            if suffix.as_os_str().is_empty() {
                "~".to_string()
            } else {
                format!("~/{}", suffix.display())
            }
        } else {
            cwd.display().to_string()
        }
    } else {
        cwd.display().to_string()
    };

    if prompt_style == "cwd" {
        let raw = format!("rusty [{}]> ", display_path);
        let styled = format!(
            "{} {}{} ",
            "rusty".cyan().bold(),
            format!("[{}]", display_path).bright_blue(),
            ">".green().bold()
        );
        return (raw, styled);
    }

    // Default: "git_cwd"
    let branch = get_git_branch();

    match branch {
        Some(b) => {
            let raw = format!("rusty ({}) [{}]> ", b, display_path);
            let styled = format!(
                "{} {} {}{} ",
                "rusty".cyan().bold(),
                format!("({})", b).magenta(),
                format!("[{}]", display_path).bright_blue(),
                ">".green().bold()
            );
            (raw, styled)
        }
        None => {
            let raw = format!("rusty [{}]> ", display_path);
            let styled = format!(
                "{} {}{} ",
                "rusty".cyan().bold(),
                format!("[{}]", display_path).bright_blue(),
                ">".green().bold()
            );
            (raw, styled)
        }
    }
}

/// Formats a latency badge: [LLM: 180ms | Exec: 12ms] or [Exec: 14ms].
pub fn format_timing_badge(
    llm_duration: Option<std::time::Duration>,
    exec_duration: Option<std::time::Duration>,
) -> String {
    let mut parts = Vec::new();
    if let Some(llm) = llm_duration {
        parts.push(format!("LLM: {}", format_duration(llm)));
    }
    if let Some(exec) = exec_duration {
        parts.push(format!("Exec: {}", format_duration(exec)));
    }

    if parts.is_empty() {
        String::new()
    } else {
        format!("{}", format!("[{}]", parts.join(" | ")).dimmed())
    }
}

/// Formats a duration nicely in milliseconds or seconds.
pub fn format_duration(d: std::time::Duration) -> String {
    let millis = d.as_millis();
    if millis < 1000 {
        format!("{}ms", millis)
    } else {
        format!("{:.2}s", d.as_secs_f64())
    }
}

pub fn create_editor(
    is_parameter_mode: bool,
) -> Result<rustyline::Editor<completion::RustyHelper, rustyline::history::DefaultHistory>, rustyline::error::ReadlineError> {
    let builder = rustyline::Config::builder()
        .completion_type(rustyline::CompletionType::Circular);

    let builder = match builder.max_history_size(2000) {
        Ok(b) => b,
        Err(_) => rustyline::Config::builder().completion_type(rustyline::CompletionType::Circular),
    };

    let builder = match builder.history_ignore_dups(true) {
        Ok(b) => b,
        Err(_) => rustyline::Config::builder().completion_type(rustyline::CompletionType::Circular),
    };

    let config = builder.build();
    let mut rl = rustyline::Editor::with_config(config)?;
    rl.set_helper(Some(completion::RustyHelper::new(is_parameter_mode)));
    Ok(rl)
}

pub fn prompt_clarification_input(prompt_label: &str) -> Option<String> {
    let mut rl = match create_editor(true) {
        Ok(editor) => editor,
        Err(_) => {
            use std::io::{self, Write};
            print!("{} ", prompt_label.bright_cyan().bold());
            io::stdout().flush().ok();

            let mut input = String::new();
            match io::stdin().read_line(&mut input) {
                Ok(n) if n > 0 => {
                    let trimmed = input.trim().to_string();
                    if trimmed.is_empty() {
                        return None;
                    } else {
                        return Some(trimmed);
                    }
                }
                _ => return None,
            }
        }
    };

    let prompt = format!("{} ", prompt_label.bright_cyan().bold());
    match rl.readline(&prompt) {
        Ok(line) => {
            let trimmed = line.trim().to_string();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed)
            }
        }
        _ => None,
    }
}

pub fn print_question_answer(query: &str, answer: &str, is_detailed: bool) {
    let mode_badge = if is_detailed {
        "[DETAILED EXPLANATION]".bright_blue().bold()
    } else {
        "[BRIEF ANSWER]".cyan().bold()
    };

    println!();
    println!("{} {}  {}", "Question:".bold(), query.white().bold(), mode_badge);
    println!();
    println!("{}", "Answer:".bold());
    render_markdown(answer);
    println!();
}

pub fn print_error(msg: &str) {
    eprintln!();
    eprintln!("{} {}", "Error:".red().bold(), msg);
    eprintln!();
}

pub struct DiagnosticContext<'a> {
    pub user_input: &'a str,
    pub entities: &'a [crate::entity::Entity],
    pub model: &'a str,
    pub host: &'a str,
    pub temperature: f32,
    pub raw_json: &'a str,
    pub action_name: &'a str,
    pub validated_params: Option<&'a HashMap<String, SemanticValue>>,
    pub target: Option<&'a ExecutionTarget>,
}

pub fn print_diagnostic_trace(ctx: &DiagnosticContext) {
    println!();
    println!("{}", "=================== DIAGNOSTIC TRACE (-v) ===================".magenta().bold());
    println!("{}: {:?}", "1. User Input".bold(), ctx.user_input);

    if ctx.entities.is_empty() {
        println!("{}: none detected", "2. Resolved Entities".bold());
    } else {
        println!("{}:", "2. Resolved Entities".bold());
        for e in ctx.entities {
            println!("   - [{}] raw: {:?} -> resolved: {:?}", e.kind.as_str().cyan(), e.raw_value, e.resolved_value);
        }
    }

    println!("{}:", "3. Model Configuration".bold());
    println!("   - Host: {}", ctx.host);
    println!("   - Model: {}", ctx.model);
    println!("   - Temperature: {}", ctx.temperature);

    println!("{}:", "4. LLM Raw JSON".bold());
    println!("   {}", ctx.raw_json.trim());

    println!("{}: {}", "5. Parsed Action".bold(), ctx.action_name.cyan().bold());

    if let Some(params) = ctx.validated_params {
        println!("{}:", "6. Validated & Resolved Parameters".bold());
        for (k, v) in params {
            println!("   - {}: {:?}", k.cyan(), v.to_display_string());
        }
    }

    if let Some(t) = ctx.target {
        match t {
            ExecutionTarget::Process { executable, argv } => {
                println!("{}: {}", "7. Executable".bold(), executable.bright_cyan().bold());
                println!("{}: {:?}", "8. Arguments (argv)".bold(), argv);
            }
            ExecutionTarget::Builtin(crate::registry::spec::BuiltinAction::ChangeDirectory { target_path }) => {
                println!("{}: {}", "7. Executable".bold(), "builtin change_directory".bright_cyan().bold());
                println!("{}: {:?}", "8. Target Path".bold(), target_path);
            }
        }
    }
    println!("{}", "=============================================================".magenta().bold());
    println!();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_get_git_branch_in_current_repo() {
        let branch = get_git_branch();
        assert!(branch.is_some());
        assert_eq!(branch.unwrap(), "main");
    }

    #[test]
    fn test_get_prompt_parts() {
        let (raw, styled) = get_prompt_parts("git_cwd");
        assert!(raw.starts_with("rusty (main) ["));
        assert!(raw.ends_with("]> "));
        assert!(styled.contains("rusty"));
        assert!(styled.contains("main"));

        let (raw_min, styled_min) = get_prompt_parts("minimal");
        assert_eq!(raw_min, "rusty> ");
        assert!(styled_min.contains("rusty>"));

        let (raw_cwd, styled_cwd) = get_prompt_parts("cwd");
        assert!(raw_cwd.starts_with("rusty ["));
        assert!(raw_cwd.ends_with("]> "));
        assert!(!raw_cwd.contains("(main)"));
        assert!(styled_cwd.contains("rusty"));
    }

    #[test]
    fn test_format_timing_badge() {
        use std::time::Duration;
        let badge = format_timing_badge(Some(Duration::from_millis(150)), Some(Duration::from_millis(12)));
        assert!(badge.contains("LLM: 150ms"));
        assert!(badge.contains("Exec: 12ms"));

        let exec_only = format_timing_badge(None, Some(Duration::from_millis(25)));
        assert!(exec_only.contains("Exec: 25ms"));
        assert!(!exec_only.contains("LLM"));
    }
}
