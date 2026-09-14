use super::GenericCommand;

pub const DISALLOWED_COMMANDS: &[&str] = &[
    "rm", "rmdir", "sudo", "su", "dd", "mkfs", "kill", "pkill", "killall",
    "chmod", "chown", "reboot", "shutdown", "poweroff", "init",
];

#[derive(Debug, PartialEq, Eq)]
pub enum ValidationError {
    UnknownBaseCommand(String),
    DisallowedCommandFound {
        disallowed: String,
        reason: String,
    },
    EmptyCommand,
}

impl std::fmt::Display for ValidationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownBaseCommand(cmd) => write!(
                f,
                "Command '{}' is not in the MVP allowed command set (available: {}).",
                cmd,
                GenericCommand::all_names().join(", ")
            ),
            Self::DisallowedCommandFound { disallowed, reason } => write!(
                f,
                "Security check failed: Command contains '{}'. {}",
                disallowed, reason
            ),
            Self::EmptyCommand => write!(f, "Generated command is empty."),
        }
    }
}

impl std::error::Error for ValidationError {}

/// Normalizes the command by ensuring it begins with the base command if omitted.
pub fn normalize_command(base_cmd_str: &str, full_command: &str) -> String {
    let trimmed = full_command.trim();
    let first_token = trimmed.split_whitespace().next().unwrap_or("");
    if first_token == base_cmd_str {
        trimmed.to_string()
    } else {
        format!("{} {}", base_cmd_str, trimmed)
    }
}

/// Validates that:
/// 1. The base command is in the GenericCommand enum.
/// 2. No disallowed commands (like rm, sudo, etc.) are smuggled in anywhere in the command line.
pub fn validate_command(base_cmd_str: &str, full_command: &str) -> Result<GenericCommand, ValidationError> {
    let trimmed = full_command.trim();
    if trimmed.is_empty() {
        return Err(ValidationError::EmptyCommand);
    }

    // 1. Verify base command matches GenericCommand enum
    let generic_cmd = GenericCommand::from_str(base_cmd_str)
        .ok_or_else(|| ValidationError::UnknownBaseCommand(base_cmd_str.to_string()))?;

    // 2. Tokenize and check for disallowed commands anywhere in the full command
    // Splits by spaces and common shell delimiters
    let delimiters = [' ', '|', ';', '&', '`', '(', ')', '\n', '\t'];
    let tokens: Vec<&str> = trimmed
        .split(|c: char| delimiters.contains(&c))
        .map(|s| s.trim_matches(|c: char| c == '"' || c == '\'' || c == '$'))
        .filter(|s| !s.is_empty())
        .collect();

    for token in tokens {
        for &disallowed in DISALLOWED_COMMANDS {
            if token == disallowed {
                return Err(ValidationError::DisallowedCommandFound {
                    disallowed: disallowed.to_string(),
                    reason: format!(
                        "Potentially dangerous or unmonitored command '{}' is restricted in the MVP. It will be added in a future phase with dedicated safety checks.",
                        disallowed
                    ),
                });
            }
        }
    }

    Ok(generic_cmd)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_valid_read_command() {
        let res = validate_command("find", "find . -name '*.py'");
        assert!(res.is_ok());
        assert_eq!(res.unwrap(), GenericCommand::Find);
    }

    #[test]
    fn test_valid_write_command() {
        let res = validate_command("mkdir", "mkdir -p src/test");
        assert!(res.is_ok());
        assert_eq!(res.unwrap(), GenericCommand::Mkdir);
    }

    #[test]
    fn test_disallowed_rm_base() {
        let res = validate_command("rm", "rm -rf node_modules");
        assert!(matches!(res, Err(ValidationError::UnknownBaseCommand(_))));
    }

    #[test]
    fn test_smuggled_rm_in_find_exec() {
        let res = validate_command("find", "find . -name '*.tmp' -exec rm {} +");
        assert!(matches!(res, Err(ValidationError::DisallowedCommandFound { .. })));
    }

    #[test]
    fn test_smuggled_sudo() {
        let res = validate_command("cat", "sudo cat /etc/shadow");
        assert!(matches!(res, Err(ValidationError::DisallowedCommandFound { .. })));
    }

    #[test]
    fn test_normalize_command() {
        assert_eq!(
            normalize_command("mkdir", "test_folder"),
            "mkdir test_folder"
        );
        assert_eq!(
            normalize_command("mkdir", "mkdir test_folder"),
            "mkdir test_folder"
        );
    }
}
