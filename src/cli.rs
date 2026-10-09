use clap::Parser;

#[derive(Parser, Debug)]
#[command(
    name = "rusty-cli",
    version = "0.1.0",
    about = "Translate natural language to bash commands and answer terminal questions using local Ollama.",
    after_help = "EXAMPLES:\n  rusty-cli -c \"find all python files in this directory\"\n  rusty-cli -c \"create folder called test_dir\" -x\n  rusty-cli -q \"what does chmod +x do?\""
)]
pub struct Cli {
    /// Natural language prompt to translate into a bash command
    #[arg(short = 'c', long = "command", value_name = "PROMPT", conflicts_with = "question")]
    pub command: Option<String>,

    /// Ask a question about bash commands, flags, or shell concepts
    #[arg(short = 'q', long = "question", value_name = "QUERY", conflicts_with = "command")]
    pub question: Option<String>,

    /// Request a detailed answer directly in question mode (-q)
    #[arg(short = 'd', long = "detailed", default_value_t = false)]
    pub detailed: bool,

    /// Force execution of write/mutating commands without asking for confirmation
    #[arg(short = 'x', long = "execute", default_value_t = false)]
    pub execute: bool,

    /// Explain a prompt or command and its flags without running it immediately
    #[arg(short = 'e', long = "explain", value_name = "PROMPT", conflicts_with_all = ["command", "question"])]
    pub explain: Option<String>,

    /// Ollama model name (overrides config file default)
    #[arg(short = 'm', long = "model")]
    pub model: Option<String>,

    /// Ollama host base URL (overrides config file endpoint)
    #[arg(long = "host")]
    pub host: Option<String>,

    /// Explicit inference temperature override (default: 0.0 for -c, 0.7 for -q)
    #[arg(long = "temperature")]
    pub temperature: Option<f32>,

    /// Initialize default configuration file at ~/.config/rusty/config.toml
    #[arg(long = "init-config", default_value_t = false)]
    pub init_config: bool,

    /// Print current resolved configuration
    #[arg(long = "show-config", default_value_t = false)]
    pub show_config: bool,

    /// Enable verbose diagnostic trace logging (shows full transformation pipeline)
    #[arg(short = 'v', long = "verbose", default_value_t = false)]
    pub verbose: bool,

    /// Launch interactive shell session with tab completion for @path{} and file paths
    #[arg(short = 'i', long = "interactive", default_value_t = false)]
    pub interactive: bool,

    /// Disable automatic terminal pagination for long command output
    #[arg(long = "no-pager", default_value_t = false)]
    pub no_pager: bool,

    /// Preview the semantic action and execution target without running it
    #[arg(long = "dry-run", default_value_t = false)]
    pub dry_run: bool,

    /// Generate shell completion script to stdout (bash, zsh, fish, powershell, elvish)
    #[arg(long = "completions", value_name = "SHELL")]
    pub completions: Option<clap_complete::Shell>,

    /// Automatically install shell completion for current shell (zsh or bash)
    #[arg(long = "install-completions", default_value_t = false)]
    pub install_completions: bool,

    /// Compile and install the latest rusty-cli binary and shell completions system-wide
    #[arg(long = "install", default_value_t = false)]
    pub install: bool,

    /// Natural language prompt passed as positional arguments
    #[arg(value_name = "PROMPT")]
    pub prompt_args: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_explain_short_flag() {
        let args = Cli::try_parse_from(["rusty-cli", "-e", "find all rust files"]).unwrap();
        assert_eq!(args.explain, Some("find all rust files".to_string()));
    }

    #[test]
    fn test_explain_long_flag() {
        let args = Cli::try_parse_from(["rusty-cli", "--explain", "tar -czvf test.tar.gz src"]).unwrap();
        assert_eq!(args.explain, Some("tar -czvf test.tar.gz src".to_string()));
    }

    #[test]
    fn test_positional_explain_args() {
        let args = Cli::try_parse_from(["rusty-cli", "explain", "list", "all", "files"]).unwrap();
        assert_eq!(args.prompt_args, vec!["explain", "list", "all", "files"]);
    }
}

