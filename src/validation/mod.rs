pub mod error;
pub mod placeholder;

pub use error::ValidationError;
#[allow(unused_imports)]
pub use placeholder::{PlaceholderGuard, PlaceholderIssue};

use crate::ir::value::SemanticValue;
use crate::ir::CommandAction;
use crate::registry::parameter::{ParameterSpec, ParameterType};
use crate::registry::{CommandRegistry, SupportedCommand};
use std::collections::HashMap;

/// Expands leading `~` or `~/` to HOME, strips accidental leaked shell commands (e.g. 'find ./dir' -> './dir'),
/// and normalizes natural language references like 'this directory' or 'current directory' to '.'
pub fn resolve_path(path: &str) -> String {
    let mut trimmed = path.trim().trim_matches(|c: char| c == '\'' || c == '"').to_string();

    // Strip accidental shell command prefix if LLM leaked command name into path parameter
    for prefix in &["find ", "ls ", "grep ", "cd ", "mkdir ", "cp ", "mv "] {
        if trimmed.starts_with(prefix) {
            trimmed = trimmed[prefix.len()..].trim().to_string();
        }
    }

    if trimmed == "this directory" || trimmed == "current directory" || trimmed == "here" || trimmed.is_empty() {
        return ".".to_string();
    }
    if trimmed == "root" || trimmed == "the root" || trimmed == "root directory" || trimmed == "the root directory" {
        return "/".to_string();
    }
    if trimmed == "/root" && !std::path::Path::new("/root").exists() {
        return "/".to_string();
    }
    if trimmed == "~" {
        std::env::var("HOME").unwrap_or_else(|_| "~".to_string())
    } else if let Some(stripped) = trimmed.strip_prefix("~/") {
        if let Ok(home) = std::env::var("HOME") {
            format!("{}/{}", home.trim_end_matches('/'), stripped)
        } else {
            trimmed
        }
    } else {
        trimmed
    }
}

/// Contextual post-LLM refinement:
/// Corrects common LLM misclassifications and hallucinated boolean flags based on ground-truth user text.
pub fn normalize_semantic_action(raw_prompt: &str, action: &mut CommandAction) {
    let lower = raw_prompt.to_lowercase();

    // 1. If LLM picked `find` for a directory sorting or hidden file listing request, remap to `list`
    // (since find cannot sort by time or size, but ls can)
    if action.command == SupportedCommand::Find {
        let is_sort_request = lower.contains("sorted by time")
            || lower.contains("sort by time")
            || lower.contains("sorted by date")
            || lower.contains("sort by date")
            || lower.contains("sorted by size")
            || lower.contains("sort by size")
            || lower.contains("newest first")
            || lower.contains("oldest first");

        let is_hidden_listing = (lower.contains("hidden files") || lower.contains("dotfiles"))
            && (lower.contains("show") || lower.contains("list"));

        if is_sort_request || is_hidden_listing {
            action.command = SupportedCommand::List;
            if lower.contains("time") || lower.contains("date") || lower.contains("newest") || lower.contains("oldest") {
                action.parameters.insert("sort_by_time".to_string(), SemanticValue::Boolean(true));
            } else if lower.contains("size") {
                action.parameters.insert("sort_by_size".to_string(), SemanticValue::Boolean(true));
            }
            if lower.contains("hidden") || lower.contains("all files") || lower.contains("dotfiles") {
                action.parameters.insert("all".to_string(), SemanticValue::Boolean(true));
            }
        }
    }

    // 2. Remap `find` to `grep` if user asked to search for text/code/TODO inside files
    if action.command == SupportedCommand::Find {
        let is_text_search = lower.contains("for todo")
            || lower.contains("fn main")
            || (lower.contains("recursively for ") && !lower.contains("files"))
            || (lower.contains("search ") && lower.contains("showing line numbers"));

        if is_text_search {
            action.command = SupportedCommand::Grep;
            if lower.contains("todo") {
                action.parameters.insert("pattern".to_string(), SemanticValue::String("TODO".to_string()));
            } else if lower.contains("fn main") {
                action.parameters.insert("pattern".to_string(), SemanticValue::String("fn main".to_string()));
            }
            action.parameters.insert("recursive".to_string(), SemanticValue::Boolean(true));
            if lower.contains("line number") || lower.contains("showing line numbers") {
                action.parameters.insert("line_numbers".to_string(), SemanticValue::Boolean(true));
            }
            if lower.contains("ignoring capitalization") || lower.contains("case-insensitive") || lower.contains("ignore case") {
                action.parameters.insert("ignore_case".to_string(), SemanticValue::Boolean(true));
            }
        }
    }

    // 3. For `find`: extract extension if user mentioned a language/file type and LLM omitted `name`
    if action.command == SupportedCommand::Find {
        if !action.parameters.contains_key("name") {
            if lower.contains("python") {
                action.parameters.insert("name".to_string(), SemanticValue::String("*.py".to_string()));
            } else if lower.contains("rust") {
                action.parameters.insert("name".to_string(), SemanticValue::String("*.rs".to_string()));
            } else if lower.contains("javascript") || lower.contains("js files") {
                action.parameters.insert("name".to_string(), SemanticValue::String("*.js".to_string()));
            } else if lower.contains("typescript") || lower.contains("ts files") {
                action.parameters.insert("name".to_string(), SemanticValue::String("*.ts".to_string()));
            } else if lower.contains("json") {
                action.parameters.insert("name".to_string(), SemanticValue::String("*.json".to_string()));
            } else if lower.contains("yaml") || lower.contains("yml") {
                action.parameters.insert("name".to_string(), SemanticValue::String("*.yaml".to_string()));
            } else if lower.contains("log files") || lower.contains("logs") {
                action.parameters.insert("name".to_string(), SemanticValue::String("*.log".to_string()));
            }
        }

        // Check for directory search constraints
        if lower.contains("directories named") || lower.contains("folders named") || lower.contains("directory named") || lower.contains("folder named") {
            action.parameters.insert("file_type".to_string(), SemanticValue::String("directory".to_string()));
            if !action.parameters.contains_key("name") {
                if let Some(idx) = lower.find("named ") {
                    let after = &raw_prompt[idx + 6..];
                    if let Some(first_word) = after.split_whitespace().next() {
                        let clean = first_word.trim_matches(|c: char| c == '\'' || c == '"' || c == ',' || c == '.');
                        if !clean.is_empty() && clean != "in" && clean != "@path" {
                            action.parameters.insert("name".to_string(), SemanticValue::String(clean.to_string()));
                        }
                    }
                }
            }
        }

        // Check for max_depth
        if !action.parameters.contains_key("max_depth") {
            if lower.contains("2 directories deep") || lower.contains("2 levels deep") || lower.contains("depth 2") {
                action.parameters.insert("max_depth".to_string(), SemanticValue::Integer(2));
            } else if lower.contains("1 directory deep") || lower.contains("1 level deep") || lower.contains("depth 1") {
                action.parameters.insert("max_depth".to_string(), SemanticValue::Integer(1));
            } else if lower.contains("3 directories deep") || lower.contains("3 levels deep") || lower.contains("depth 3") {
                action.parameters.insert("max_depth".to_string(), SemanticValue::Integer(3));
            }
        }
    }

    // 4. For `grep`: ensure flags from ground truth prompt are respected
    if action.command == SupportedCommand::Grep {
        let explicit_ignore_case = lower.contains("ignoring capitalization")
            || lower.contains("case-insensitive")
            || lower.contains("ignore case")
            || lower.contains("case-agnostic")
            || lower.contains("regardless of case")
            || lower.contains("no case");
        if explicit_ignore_case {
            action.parameters.insert("ignore_case".to_string(), SemanticValue::Boolean(true));
        } else {
            action.parameters.insert("ignore_case".to_string(), SemanticValue::Boolean(false));
        }

        let explicit_line_numbers = lower.contains("line number")
            || lower.contains("line numbers")
            || lower.contains("showing line numbers")
            || lower.contains("with line numbers");
        if explicit_line_numbers {
            action.parameters.insert("line_numbers".to_string(), SemanticValue::Boolean(true));
        } else {
            action.parameters.insert("line_numbers".to_string(), SemanticValue::Boolean(false));
        }
    }

    // 5. For `touch`: ensure path is not '.' if user named a file
    if action.command == SupportedCommand::Touch {
        let path_is_dot = match action.parameters.get("path") {
            Some(SemanticValue::String(s)) => s == "." || s == "./",
            _ => true,
        };
        if path_is_dot {
            for word in raw_prompt.split_whitespace() {
                let clean = word.trim_matches(|c: char| c == '\'' || c == '"' || c == '{' || c == '}' || c == '@');
                let clean_name = clean.strip_prefix("path{").unwrap_or(clean).trim_matches('}');
                if clean_name.contains('.') && !clean_name.starts_with('.') {
                    action.parameters.insert("path".to_string(), SemanticValue::String(clean_name.to_string()));
                    break;
                }
            }
        }
    }

    // 6. Reverse hallucination guard for `list` command:
    // Models frequently suffer from negation-blindness and set reverse = true for "sorted by time".
    // Only allow reverse = true if the prompt explicitly contains a reversal keyword.
    if action.command == SupportedCommand::List {
        let explicit_reverse = lower.contains("reverse")
            || lower.contains("reversed")
            || lower.contains("oldest")
            || lower.contains("smallest")
            || lower.contains("ascending")
            || lower.contains("bottom-up");

        if !explicit_reverse {
            action.parameters.insert("reverse".to_string(), SemanticValue::Boolean(false));
        }
    }
}

/// Sanitizes pattern/name parameters by stripping shell glob recursion prefixes like `**/`
/// (since recursion is controlled by the command builder and parameters).
pub fn sanitize_pattern(pattern: &str) -> String {
    let trimmed = pattern.trim().trim_matches(|c: char| c == '\'' || c == '"');
    let no_recursive = trimmed.strip_prefix("**/").unwrap_or(trimmed);
    let no_dot_slash = no_recursive.strip_prefix("./").unwrap_or(no_recursive);
    no_dot_slash.to_string()
}

/// Strict pipeline stage:
/// 1. Verifies the action is supported.
/// 2. Rejects any unknown parameters (strict schema enforcement).
/// 3. Ensures all required parameters are provided.
/// 4. Validates parameter types and enum variants.
/// 5. Injects semantic defaults specified in CommandSpec.
/// 6. Resolves and normalizes paths (safe ~ expansion).
pub fn validate_and_process(
    registry: &CommandRegistry,
    action: &CommandAction,
) -> Result<HashMap<String, SemanticValue>, ValidationError> {
    let spec = registry
        .get(action.command)
        .ok_or_else(|| ValidationError::UnknownAction(action.command.as_str().to_string()))?;

    let spec_params = spec.parameters();

    // 1. Strict unknown parameter check (additionalProperties: false)
    for key in action.parameters.keys() {
        if !spec_params.iter().any(|p| p.name == key) {
            return Err(ValidationError::UnknownParameter {
                command: action.command.as_str().to_string(),
                parameter: key.clone(),
            });
        }
    }

    // 2. Check required parameters
    for param in spec_params {
        if param.required && !action.parameters.contains_key(param.name) {
            return Err(ValidationError::MissingRequiredParameter {
                command: action.command.as_str().to_string(),
                parameter: param.name.to_string(),
            });
        }
    }

    // 3. Type check, apply defaults, and resolve paths
    let mut processed = HashMap::new();

    for param in spec_params {
        if let Some(val) = action.parameters.get(param.name) {
            let validated_val = validate_value_type(param, val)?;
            processed.insert(param.name.to_string(), validated_val);
        } else if let Some(default_val) = &param.default_value {
            let processed_default = if param.param_type == ParameterType::Path {
                if let Some(path_str) = default_val.as_str() {
                    SemanticValue::String(resolve_path(path_str))
                } else {
                    default_val.clone()
                }
            } else {
                default_val.clone()
            };
            processed.insert(param.name.to_string(), processed_default);
        }
    }

    Ok(processed)
}

fn validate_value_type(
    param: &ParameterSpec,
    val: &SemanticValue,
) -> Result<SemanticValue, ValidationError> {
    match (&param.param_type, val) {
        (ParameterType::String, SemanticValue::String(s)) => {
            if param.name == "name" || param.name == "pattern" {
                Ok(SemanticValue::String(sanitize_pattern(s)))
            } else {
                Ok(SemanticValue::String(s.clone()))
            }
        }
        (ParameterType::Path, SemanticValue::String(s)) => {
            Ok(SemanticValue::String(resolve_path(s)))
        }
        (ParameterType::Boolean, SemanticValue::Boolean(b)) => {
            Ok(SemanticValue::Boolean(*b))
        }
        (ParameterType::Integer, SemanticValue::Integer(i)) => {
            Ok(SemanticValue::Integer(*i))
        }
        (ParameterType::Enum(allowed), SemanticValue::String(s)) => {
            if allowed.contains(s) {
                Ok(SemanticValue::String(s.clone()))
            } else {
                Err(ValidationError::InvalidEnumValue {
                    parameter: param.name.to_string(),
                    allowed: allowed.clone(),
                    found: s.clone(),
                })
            }
        }
        (expected_type, actual_val) => Err(ValidationError::InvalidType {
            parameter: param.name.to_string(),
            expected: format!("{:?}", expected_type),
            found: actual_val.to_display_string(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::SupportedCommand;

    #[test]
    fn test_reject_unknown_parameter() {
        let registry = CommandRegistry::default_registry();
        let mut params = HashMap::new();
        params.insert("path".to_string(), SemanticValue::String("test".to_string()));
        params.insert("unknown_flag".to_string(), SemanticValue::Boolean(true));

        let action = CommandAction::new(SupportedCommand::Mkdir, params);
        let res = validate_and_process(&registry, &action);

        assert!(matches!(
            res,
            Err(ValidationError::UnknownParameter { parameter, .. }) if parameter == "unknown_flag"
        ));
    }

    #[test]
    fn test_missing_required_parameter() {
        let registry = CommandRegistry::default_registry();
        let params = HashMap::new(); // missing "source" and "destination"
        let action = CommandAction::new(SupportedCommand::Copy, params);

        let res = validate_and_process(&registry, &action);
        assert!(matches!(res, Err(ValidationError::MissingRequiredParameter { .. })));
    }

    #[test]
    fn test_defaults_applied() {
        let registry = CommandRegistry::default_registry();
        let mut params = HashMap::new();
        params.insert("name".to_string(), SemanticValue::String("*.py".to_string()));

        let action = CommandAction::new(SupportedCommand::Find, params);
        let processed = validate_and_process(&registry, &action).expect("Validation should succeed");

        assert_eq!(
            processed.get("path"),
            Some(&SemanticValue::String(".".to_string()))
        );
        assert_eq!(
            processed.get("file_type"),
            Some(&SemanticValue::String("any".to_string()))
        );
    }

    #[test]
    fn test_path_tilde_expansion() {
        std::env::set_var("HOME", "/users/mockhome");
        assert_eq!(resolve_path("~"), "/users/mockhome");
        assert_eq!(resolve_path("~/Projects/test"), "/users/mockhome/Projects/test");
        assert_eq!(resolve_path("relative/path"), "relative/path");
    }

    #[test]
    fn test_root_path_normalization() {
        assert_eq!(resolve_path("root"), "/");
        assert_eq!(resolve_path("the root directory"), "/");
        if !std::path::Path::new("/root").exists() {
            assert_eq!(resolve_path("/root"), "/");
        }
    }

    #[test]
    fn test_prevent_shell_leakage_in_name() {
        let registry = CommandRegistry::default_registry();
        let mut params = HashMap::new();
        params.insert("name".to_string(), SemanticValue::String("**/*.py".to_string()));
        let action = CommandAction::new(SupportedCommand::Find, params);

        let validated = validate_and_process(&registry, &action).unwrap();
        assert_eq!(validated.get("name").unwrap().as_str(), Some("*.py"));
    }

    #[test]
    fn test_prevent_shell_leakage_in_path() {
        let registry = CommandRegistry::default_registry();
        let mut params = HashMap::new();
        params.insert("path".to_string(), SemanticValue::String("find ./this directory".to_string()));
        let action = CommandAction::new(SupportedCommand::Find, params);

        let validated = validate_and_process(&registry, &action).unwrap();
        assert_eq!(validated.get("path").unwrap().as_str(), Some("./this directory"));
    }

    #[test]
    fn test_normalize_semantic_action_reverses_only_when_explicit() {
        // User did NOT ask for reverse -> reverse is forced to false
        let mut params = HashMap::new();
        params.insert("sort_by_time".to_string(), SemanticValue::Boolean(true));
        params.insert("reverse".to_string(), SemanticValue::Boolean(true)); // hallucinated true
        let mut action = CommandAction::new(SupportedCommand::List, params);

        normalize_semantic_action("list all files including hidden ones sorted by time", &mut action);
        assert_eq!(action.parameters.get("reverse"), Some(&SemanticValue::Boolean(false)));

        // User DID ask for oldest -> reverse is preserved as true
        let mut params2 = HashMap::new();
        params2.insert("sort_by_time".to_string(), SemanticValue::Boolean(true));
        params2.insert("reverse".to_string(), SemanticValue::Boolean(true));
        let mut action2 = CommandAction::new(SupportedCommand::List, params2);

        normalize_semantic_action("show oldest files first", &mut action2);
        assert_eq!(action2.parameters.get("reverse"), Some(&SemanticValue::Boolean(true)));
    }

    #[test]
    fn test_normalize_semantic_action_remaps_find_to_list_for_sorting() {
        let params = HashMap::new();
        let mut action = CommandAction::new(SupportedCommand::Find, params);

        normalize_semantic_action("list all files including hidden ones sorted by time", &mut action);
        assert_eq!(action.command, SupportedCommand::List);
        assert_eq!(action.parameters.get("sort_by_time"), Some(&SemanticValue::Boolean(true)));
        assert_eq!(action.parameters.get("all"), Some(&SemanticValue::Boolean(true)));
        assert_eq!(action.parameters.get("reverse"), Some(&SemanticValue::Boolean(false)));
    }
}
