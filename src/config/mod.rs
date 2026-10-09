use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RustyConfig {
    #[serde(default)]
    pub model: ModelConfig,
    #[serde(default)]
    pub repl: ReplConfig,
    #[serde(default)]
    pub aliases: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelConfig {
    #[serde(default = "default_model")]
    pub default: String,
    #[serde(default = "default_endpoint")]
    pub endpoint: String,
    pub temperature: Option<f32>,
}

fn default_model() -> String {
    "qwen2.5-coder:7b".to_string()
}

fn default_endpoint() -> String {
    "http://127.0.0.1:11434".to_string()
}

impl Default for ModelConfig {
    fn default() -> Self {
        Self {
            default: default_model(),
            endpoint: default_endpoint(),
            temperature: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplConfig {
    #[serde(default = "default_prompt_style")]
    pub prompt_style: String,
    #[serde(default = "default_true")]
    pub show_timings: bool,
    #[serde(default = "default_true")]
    pub pager: bool,
    #[serde(default)]
    pub auto_confirm: bool,
}

fn default_prompt_style() -> String {
    "git_cwd".to_string()
}

fn default_true() -> bool {
    true
}

impl Default for ReplConfig {
    fn default() -> Self {
        Self {
            prompt_style: default_prompt_style(),
            show_timings: true,
            pager: true,
            auto_confirm: false,
        }
    }
}

impl Default for RustyConfig {
    fn default() -> Self {
        let mut aliases = HashMap::new();
        aliases.insert(
            "ll".to_string(),
            "list all files including hidden ones with sizes and details".to_string(),
        );
        aliases.insert("st".to_string(), "!git status".to_string());
        aliases.insert("gl".to_string(), "!git log --oneline -n 10".to_string());

        Self {
            model: ModelConfig::default(),
            repl: ReplConfig::default(),
            aliases,
        }
    }
}

impl RustyConfig {
    /// Loads configuration from ~/.config/rusty/config.toml or ~/.rusty_config.toml.
    /// Falls back to defaults if not found or unparseable.
    pub fn load() -> Self {
        if let Some(path) = Self::find_config_file() {
            if let Ok(content) = std::fs::read_to_string(&path) {
                match toml::from_str::<RustyConfig>(&content) {
                    Ok(cfg) => return cfg,
                    Err(e) => {
                        eprintln!(
                            "\x1b[33mWarning: Failed to parse config file at '{}': {}. Using defaults.\x1b[0m",
                            path.display(),
                            e
                        );
                    }
                }
            }
        }
        Self::default()
    }

    /// Locates the config file in ~/.config/rusty/config.toml or ~/.rusty_config.toml.
    pub fn find_config_file() -> Option<PathBuf> {
        let home = std::env::var("HOME").ok()?;
        let xdg_path = PathBuf::from(&home).join(".config").join("rusty").join("config.toml");
        if xdg_path.is_file() {
            return Some(xdg_path);
        }

        let home_config = PathBuf::from(&home).join(".rusty_config.toml");
        if home_config.is_file() {
            return Some(home_config);
        }

        None
    }

    /// Canonical path for ~/.config/rusty/config.toml.
    pub fn default_config_path() -> Option<PathBuf> {
        let home = std::env::var("HOME").ok()?;
        Some(PathBuf::from(home).join(".config").join("rusty").join("config.toml"))
    }

    /// Creates starter configuration file if not already present.
    pub fn init_default_config() -> std::io::Result<PathBuf> {
        let path = Self::default_config_path().ok_or_else(|| {
            std::io::Error::new(std::io::ErrorKind::NotFound, "Could not determine home directory")
        })?;

        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let default_toml = r#"# Rusty Terminal Configuration
# Location: ~/.config/rusty/config.toml

[model]
# Default Ollama model to use (override with -m / --model)
default = "qwen2.5-coder:7b"

# Ollama server base URL (override with --host)
endpoint = "http://127.0.0.1:11434"

# Optional temperature override (e.g. 0.0 for strict commands, 0.7 for creative questions)
# temperature = 0.0

[repl]
# Prompt style: "git_cwd" (branch + path), "cwd" (path only), or "minimal" (rusty> )
prompt_style = "git_cwd"

# Display execution latency badges: [LLM: 180ms | Exec: 12ms]
show_timings = true

# Use pager (less -RFX) for long outputs
pager = true

# Auto-execute safe mutation actions without confirmation
auto_confirm = false

[aliases]
# Custom natural language or shell shortcuts
ll = "list all files including hidden ones with sizes and details"
st = "!git status"
gl = "!git log --oneline -n 10"
"#;
        std::fs::write(&path, default_toml)?;
        Ok(path)
    }

    /// Resolves an alias if the prompt matches a configured alias key.
    pub fn resolve_alias(&self, prompt: &str) -> Option<String> {
        let trimmed = prompt.trim();
        self.aliases.get(trimmed).cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config_values() {
        let cfg = RustyConfig::default();
        assert_eq!(cfg.model.default, "qwen2.5-coder:7b");
        assert_eq!(cfg.model.endpoint, "http://127.0.0.1:11434");
        assert_eq!(cfg.repl.prompt_style, "git_cwd");
        assert!(cfg.repl.show_timings);
        assert!(cfg.repl.pager);
        assert!(!cfg.repl.auto_confirm);
        assert!(cfg.aliases.contains_key("ll"));
        assert!(cfg.aliases.contains_key("st"));
    }

    #[test]
    fn test_parse_custom_toml() {
        let toml_str = r#"
            [model]
            default = "llama3:latest"
            endpoint = "http://localhost:11434"
            temperature = 0.2

            [repl]
            prompt_style = "cwd"
            show_timings = false
            pager = false
            auto_confirm = true

            [aliases]
            my_test = "find all files"
        "#;

        let cfg: RustyConfig = toml::from_str(toml_str).unwrap();
        assert_eq!(cfg.model.default, "llama3:latest");
        assert_eq!(cfg.model.endpoint, "http://localhost:11434");
        assert_eq!(cfg.model.temperature, Some(0.2));
        assert_eq!(cfg.repl.prompt_style, "cwd");
        assert!(!cfg.repl.show_timings);
        assert!(!cfg.repl.pager);
        assert!(cfg.repl.auto_confirm);
        assert_eq!(cfg.resolve_alias("my_test"), Some("find all files".to_string()));
        assert_eq!(cfg.resolve_alias("unknown"), None);
    }
}
