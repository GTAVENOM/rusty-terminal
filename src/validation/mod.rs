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

    // 1. If LLM picked `find` for a directory sorting request, remap to `list`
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

        if is_sort_request {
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

    // 2. Reverse hallucination guard for `list` command:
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
