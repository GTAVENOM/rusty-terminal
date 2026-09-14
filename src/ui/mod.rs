use colored::*;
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

pub fn print_command_card(base_cmd: &str, command: &str, explanation: &str, is_write: bool) {
    let mode_badge = if is_write {
        "[WRITE / MUTATION]".yellow().bold()
    } else {
        "[READ-ONLY / SAFE]".green().bold()
    };

    println!();
    println!("{}  {}", "Base Utility:".bold(), base_cmd.cyan());
    println!("{}  {}", "Classification:".bold(), mode_badge);
    println!();
    println!("{}", "Generated Command:".bold());
    println!("  {}", command.bright_cyan().bold());
    println!();
    println!("{}", "Explanation:".bold());
    render_markdown(explanation);
    println!();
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
