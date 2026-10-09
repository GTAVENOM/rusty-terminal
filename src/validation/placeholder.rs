use crate::entity::Entity;
use crate::ir::CommandAction;
use crate::registry::command_enum::SupportedCommand;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaceholderIssue {
    pub parameter: String,
    pub found_value: String,
    pub question: String,
}

pub struct PlaceholderGuard;

impl PlaceholderGuard {
    /// Checks a user's prompt and the model-generated CommandAction for ambiguous placeholder
    /// pronouns, vague targets, or ungrounded hallucinations.
    ///
    /// If explicit typed entities (@path{...}) are present and match the parameter, they are preserved.
    /// Returns `Some(Vec<PlaceholderIssue>)` if any placeholders are detected, or `None` if clean.
    pub fn check(
        raw_prompt: &str,
        action: &CommandAction,
        entities: &[Entity],
    ) -> Option<Vec<PlaceholderIssue>> {
        let trimmed_prompt = raw_prompt.trim().to_lowercase();
        let mut issues = Vec::new();

        // 1. Check for minimal / empty prompts
        if trimmed_prompt.is_empty() {
            issues.push(PlaceholderIssue {
                parameter: "command".to_string(),
                found_value: String::new(),
                question: "Please provide a command or question.".to_string(),
            });
            return Some(issues);
        }

        if trimmed_prompt == "." {
            issues.push(PlaceholderIssue {
                parameter: "action".to_string(),
                found_value: ".".to_string(),
                question: "Please specify what action you would like to perform with the current directory.".to_string(),
            });
            return Some(issues);
        }

        // Check for compound command conjunctions (e.g. "find ... and copy ...", "find ... and then ...")
        if trimmed_prompt.contains(" and copy ")
            || trimmed_prompt.contains(" and move ")
            || trimmed_prompt.contains(" and delete ")
            || trimmed_prompt.contains(" and remove ")
            || trimmed_prompt.contains(" and then ")
        {
            issues.push(PlaceholderIssue {
                parameter: "compound_command".to_string(),
                found_value: String::new(),
                question: "Compound multi-step commands are not supported in a single action. Please execute each step separately.".to_string(),
            });
            return Some(issues);
        }

        // 2. Action-specific parameter inspection
        match action.command {
            SupportedCommand::Copy | SupportedCommand::Move => {
                let verb = if action.command == SupportedCommand::Copy { "copy" } else { "move" };

                // Check minimal keyword prompts like "copy" or "move"
                if trimmed_prompt == verb || trimmed_prompt == format!("{} file", verb) || trimmed_prompt == format!("{} folder", verb) {
                    issues.push(PlaceholderIssue {
                        parameter: "source".to_string(),
                        found_value: String::new(),
                        question: format!("Please specify which file or folder you want to {}.", verb),
                    });
                    issues.push(PlaceholderIssue {
                        parameter: "destination".to_string(),
                        found_value: String::new(),
                        question: format!("Please specify the destination directory to {} to.", verb),
                    });
                    return Some(issues);
                }

                // Check source parameter
                if let Some(src_val) = action.parameters.get("source") {
                    if let Some(src_str) = src_val.as_str() {
                        if !is_explicit_entity(src_str, entities) && is_placeholder_source(src_str) {
                            let matched_pronoun = if trimmed_prompt.split_whitespace().any(|w| w == "this") {
                                "this"
                            } else if trimmed_prompt.split_whitespace().any(|w| w == "that") {
                                "that"
                            } else if trimmed_prompt.split_whitespace().any(|w| w == "it") {
                                "it"
                            } else {
                                src_str
                            };

                            let q = if matched_pronoun == "it" || matched_pronoun == "this" || matched_pronoun == "that" {
                                format!("Which file or folder does '{}' refer to for {}?", matched_pronoun, verb)
                            } else {
                                format!("Which file or folder would you like to {}? ('{}' is ambiguous).", verb, src_str)
                            };
                            issues.push(PlaceholderIssue {
                                parameter: "source".to_string(),
                                found_value: src_str.to_string(),
                                question: q,
                            });
                        }
                    }
                }

                // Check destination parameter
                if let Some(dst_val) = action.parameters.get("destination") {
                    if let Some(dst_str) = dst_val.as_str() {
                        if !is_explicit_entity(dst_str, entities) && is_placeholder_destination(dst_str, &trimmed_prompt) {
                            let q = if dst_str.eq_ignore_ascii_case("there") {
                                format!("Where would you like to {} the file or folder? ('there' is ambiguous).", verb)
                            } else if dst_str.contains("usual place") || dst_str.contains("usual folder") {
                                format!("Where would you like to {} the file or folder? ('the usual place' is ambiguous).", verb)
                            } else if dst_str.contains("safe") || dst_str.contains("somewhere") {
                                format!("Where would you like to {} the file or folder? ('{}' is not a specific destination).", verb, dst_str)
                            } else {
                                format!("Where would you like to {} to? ('{}' is ambiguous).", verb, dst_str)
                            };
                            issues.push(PlaceholderIssue {
                                parameter: "destination".to_string(),
                                found_value: dst_str.to_string(),
                                question: q,
                            });
                        }
                    }
                }
            }

            SupportedCommand::Find => {
                // Check if user prompt used vague search descriptors
                let vague_search_descriptors = [
                    "the old files", "old files",
                    "the files i need", "files i need",
                    "the thing i was looking for", "thing i was looking for earlier", "thing i was looking for",
                    "everything important", "important files",
                    "unnecessary files",
                    "something",
                ];

                let prompt_has_vague_descriptor = vague_search_descriptors.iter().find(|&&d| trimmed_prompt.contains(d));

                if let Some(descriptor) = prompt_has_vague_descriptor {
                    // Check if the user specified a concrete extension or pattern in the prompt
                    // e.g. "old log files" would contain "log", but "the old files" does not
                    if !prompt_contains_concrete_extension(&trimmed_prompt) {
                        issues.push(PlaceholderIssue {
                            parameter: "name".to_string(),
                            found_value: action.parameters.get("name").and_then(|v| v.as_str()).unwrap_or_default().to_string(),
                            question: format!(
                                "What filename pattern, extension, or search criteria are you looking for? ('{}' is ambiguous).",
                                descriptor
                            ),
                        });
                    }
                } else if let Some(name_val) = action.parameters.get("name") {
                    if let Some(name_str) = name_val.as_str() {
                        if !is_explicit_entity(name_str, entities) && is_placeholder_search_pattern(name_str) {
                            issues.push(PlaceholderIssue {
                                parameter: "name".to_string(),
                                found_value: name_str.to_string(),
                                question: format!(
                                    "What filename pattern, extension, or search criteria are you looking for? ('{}' is ambiguous).",
                                    name_str
                                ),
                            });
                        }
                    }
                }
            }

            SupportedCommand::Mkdir => {
                if trimmed_prompt == "mkdir" || trimmed_prompt == "make a folder" || trimmed_prompt == "make a directory" {
                    issues.push(PlaceholderIssue {
                        parameter: "path".to_string(),
                        found_value: String::new(),
                        question: "Please specify the directory name to create.".to_string(),
                    });
                    return Some(issues);
                }

                // Check vague prompts like "make a folder for the project in @path{.}"
                if trimmed_prompt.contains("folder for the project") || trimmed_prompt.contains("directory for the project") {
                    // If no project name was specified in the prompt
                    if !trimmed_prompt.contains("called ") && !trimmed_prompt.contains("named ") {
                        issues.push(PlaceholderIssue {
                            parameter: "path".to_string(),
                            found_value: action.parameters.get("path").and_then(|v| v.as_str()).unwrap_or_default().to_string(),
                            question: "What would you like to name the project directory?".to_string(),
                        });
                    }
                } else if let Some(path_val) = action.parameters.get("path") {
                    if let Some(path_str) = path_val.as_str() {
                        let norm = path_str.trim().trim_matches(|c: char| c == '\'' || c == '"');
                        if norm == "." && !trimmed_prompt.contains("named .") && !trimmed_prompt.contains("called .") {
                            issues.push(PlaceholderIssue {
                                parameter: "path".to_string(),
                                found_value: norm.to_string(),
                                question: "Please specify the name of the directory to create ('.' is the current directory).".to_string(),
                            });
                        } else if (norm == "new_folder" || norm == "new folder" || norm == "new_directory" || norm == "new directory")
                            && !trimmed_prompt.contains("new_folder") && !trimmed_prompt.contains("new folder")
                        {
                            issues.push(PlaceholderIssue {
                                parameter: "path".to_string(),
                                found_value: norm.to_string(),
                                question: "What would you like to name the new directory?".to_string(),
                            });
                        }
                    }
                }
            }

            SupportedCommand::Grep => {
                if let Some(pat_val) = action.parameters.get("pattern") {
                    if let Some(pat_str) = pat_val.as_str() {
                        if is_placeholder_search_pattern(pat_str) {
                            issues.push(PlaceholderIssue {
                                parameter: "pattern".to_string(),
                                found_value: pat_str.to_string(),
                                question: format!(
                                    "What text or pattern would you like to search for? ('{}' is ambiguous).",
                                    pat_str
                                ),
                            });
                        }
                    }
                }
            }

            SupportedCommand::Remove => {
                // Check minimal keyword prompts like "rm", "delete", "remove"
                if trimmed_prompt == "rm"
                    || trimmed_prompt == "delete"
                    || trimmed_prompt == "remove"
                    || trimmed_prompt == "delete file"
                    || trimmed_prompt == "delete folder"
                    || trimmed_prompt == "remove file"
                    || trimmed_prompt == "remove folder"
                {
                    issues.push(PlaceholderIssue {
                        parameter: "path".to_string(),
                        found_value: String::new(),
                        question: "Please specify the file or directory path you want to delete.".to_string(),
                    });
                    return Some(issues);
                }

                // Check vague targets like "delete the unnecessary files", "delete it", "remove this"
                if let Some(path_val) = action.parameters.get("path") {
                    if let Some(path_str) = path_val.as_str() {
                        let is_vague = is_placeholder_source(path_str)
                            || path_str.contains("unnecessary")
                            || path_str.contains("important")
                            || trimmed_prompt.contains("unnecessary files");
                        if !is_explicit_entity(path_str, entities) && is_vague {
                            issues.push(PlaceholderIssue {
                                parameter: "path".to_string(),
                                found_value: path_str.to_string(),
                                question: format!(
                                    "Which file or directory would you like to delete? ('{}' is ambiguous).",
                                    path_str
                                ),
                            });
                        }
                    }
                }
            }

            SupportedCommand::Cat => {
                if trimmed_prompt == "cat" || trimmed_prompt == "view" || trimmed_prompt == "display" {
                    issues.push(PlaceholderIssue {
                        parameter: "path".to_string(),
                        found_value: String::new(),
                        question: "Please specify the file path you want to view.".to_string(),
                    });
                    return Some(issues);
                }
                if let Some(path_val) = action.parameters.get("path") {
                    if let Some(path_str) = path_val.as_str() {
                        if !is_explicit_entity(path_str, entities) && is_placeholder_source(path_str) {
                            issues.push(PlaceholderIssue {
                                parameter: "path".to_string(),
                                found_value: path_str.to_string(),
                                question: format!("Which file would you like to view? ('{}' is ambiguous).", path_str),
                            });
                        }
                    }
                }
            }

            SupportedCommand::Touch => {
                if trimmed_prompt == "touch" || trimmed_prompt == "create file" {
                    issues.push(PlaceholderIssue {
                        parameter: "path".to_string(),
                        found_value: String::new(),
                        question: "Please specify the file path you want to create.".to_string(),
                    });
                    return Some(issues);
                }
                if let Some(path_val) = action.parameters.get("path") {
                    if let Some(path_str) = path_val.as_str() {
                        if !is_explicit_entity(path_str, entities) && is_placeholder_source(path_str) {
                            issues.push(PlaceholderIssue {
                                parameter: "path".to_string(),
                                found_value: path_str.to_string(),
                                question: format!("Which file would you like to create? ('{}' is ambiguous).", path_str),
                            });
                        }
                    }
                }
            }

            SupportedCommand::Chmod => {
                if trimmed_prompt == "chmod" {
                    issues.push(PlaceholderIssue {
                        parameter: "path".to_string(),
                        found_value: String::new(),
                        question: "Please specify the file or directory path to change permissions for.".to_string(),
                    });
                    return Some(issues);
                }
                if let Some(path_val) = action.parameters.get("path") {
                    if let Some(path_str) = path_val.as_str() {
                        if !is_explicit_entity(path_str, entities) && is_placeholder_source(path_str) {
                            issues.push(PlaceholderIssue {
                                parameter: "path".to_string(),
                                found_value: path_str.to_string(),
                                question: format!("Which file or directory would you like to change permissions for? ('{}' is ambiguous).", path_str),
                            });
                        }
                    }
                }
            }

            _ => {}
        }

        if issues.is_empty() {
            None
        } else {
            Some(issues)
        }
    }
}

/// Checks whether a parameter value came from an explicitly typed `@path{...}` entity.
pub fn is_explicit_entity(val: &str, entities: &[Entity]) -> bool {
    let normalized = val.trim().trim_matches(|c: char| c == '\'' || c == '"');
    entities.iter().any(|e| {
        e.raw_value.trim() == normalized || e.resolved_value.trim() == normalized
    })
}

/// Determines whether a source parameter is a placeholder pronoun or vague noun phrase.
fn is_placeholder_source(val: &str) -> bool {
    let lower = val.trim().trim_matches(|c: char| c == '\'' || c == '"').to_lowercase();

    const PRONOUNS: &[&str] = &[
        "it", "this", "that", "them", "these", "those",
    ];

    const VAGUE_OBJECTS: &[&str] = &[
        "this file", "that file", "the file", "a file", "file",
        "this folder", "that folder", "the folder", "a folder", "folder",
        "this directory", "that directory", "the directory", "a directory", "directory",
        "the files", "these files", "those files", "files",
        "the item", "this item", "that item", "item",
        "something", "the thing", "unnecessary_files", "bin/unnecessary_files",
    ];

    PRONOUNS.contains(&lower.as_str()) || VAGUE_OBJECTS.contains(&lower.as_str())
}

/// Determines whether a destination parameter is a placeholder pronoun or vague destination phrase.
fn is_placeholder_destination(val: &str, raw_prompt_lower: &str) -> bool {
    let lower = val.trim().trim_matches(|c: char| c == '\'' || c == '"').to_lowercase();

    const PRONOUNS: &[&str] = &[
        "there", "this", "that", "it",
    ];

    const VAGUE_DESTINATIONS: &[&str] = &[
        "somewhere safe", "safe place", "safe location", "a safe place", "somewhere",
        "the usual place", "usual place", "the usual folder", "usual folder", "my usual folder",
        "somewhere else", "another place", "safe folder", "safe directory",
        "this folder", "that folder", "the folder", "folder",
        "this directory", "that directory", "the directory", "directory",
        "this file", "that file", "the file", "file",
    ];

    if PRONOUNS.contains(&lower.as_str()) || VAGUE_DESTINATIONS.contains(&lower.as_str()) {
        return true;
    }

    if lower.starts_with("somewhere") || lower.ends_with("safe place") || lower.ends_with("usual place") {
        return true;
    }

    // Hallucinated "new_folder" when prompt didn't mention "new_folder"
    if (lower == "new_folder" || lower == "new folder") && !raw_prompt_lower.contains("new_folder") && !raw_prompt_lower.contains("new folder") {
        return true;
    }

    false
}

/// Determines whether a search name or pattern parameter is a vague placeholder.
fn is_placeholder_search_pattern(val: &str) -> bool {
    let lower = val.trim().trim_matches(|c: char| c == '\'' || c == '"').to_lowercase();

    const VAGUE_PATTERNS: &[&str] = &[
        "the old files", "old files", "old_files",
        "the files i need", "files i need", "files_i_need",
        "the thing i was looking for earlier", "thing i was looking for earlier",
        "the thing i was looking for", "thing i was looking for",
        "everything important", "important files", "important_files",
        "unnecessary files", "unnecessary_files",
        "something", "the thing", "thing",
    ];

    VAGUE_PATTERNS.contains(&lower.as_str()) || lower.contains("looking for earlier")
}

/// Checks whether the user prompt contains concrete extension keywords.
fn prompt_contains_concrete_extension(prompt_lower: &str) -> bool {
    const COMMON_KEYWORDS: &[&str] = &[
        "log", "txt", "py", "rs", "json", "md", "csv", "toml", "yaml", "yml",
        "sh", "js", "ts", "html", "css", "c", "cpp", "h", "pdf", "png", "jpg",
        "*.log", "*.txt", "*.py", "*.rs", "*.json", "*.md",
    ];

    COMMON_KEYWORDS.iter().any(|&kw| {
        prompt_lower.split_whitespace().any(|word| {
            let clean = word.trim_matches(|c: char| !c.is_alphanumeric() && c != '*' && c != '.');
            clean == kw || clean.ends_with(&format!(".{}", kw))
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entity::EntityKind;
    use crate::ir::value::SemanticValue;
    use std::collections::HashMap;

    #[test]
    fn test_detects_pronouns_source_and_destination() {
        let mut params = HashMap::new();
        params.insert("source".to_string(), SemanticValue::String("it".to_string()));
        params.insert("destination".to_string(), SemanticValue::String("there".to_string()));

        let action = CommandAction::new(SupportedCommand::Move, params);
        let entities = vec![];

        let issues = PlaceholderGuard::check("move it there", &action, &entities).unwrap();
        assert_eq!(issues.len(), 2);
        assert_eq!(issues[0].parameter, "source");
        assert_eq!(issues[0].found_value, "it");
        assert_eq!(issues[1].parameter, "destination");
        assert_eq!(issues[1].found_value, "there");
    }

    #[test]
    fn test_detects_vague_destination_somewhere_safe() {
        let mut params = HashMap::new();
        params.insert("source".to_string(), SemanticValue::String("this file".to_string()));
        params.insert("destination".to_string(), SemanticValue::String("safe place".to_string()));

        let action = CommandAction::new(SupportedCommand::Copy, params);
        let entities = vec![];

        let issues = PlaceholderGuard::check("copy this file somewhere safe", &action, &entities).unwrap();
        assert_eq!(issues.len(), 2);
        assert_eq!(issues[0].parameter, "source");
        assert_eq!(issues[1].parameter, "destination");
    }

    #[test]
    fn test_detects_vague_destination_usual_place() {
        let mut params = HashMap::new();
        params.insert("source".to_string(), SemanticValue::String("file".to_string()));
        params.insert("destination".to_string(), SemanticValue::String("usual place".to_string()));

        let action = CommandAction::new(SupportedCommand::Move, params);
        let entities = vec![];

        let issues = PlaceholderGuard::check("move the file to the usual place", &action, &entities).unwrap();
        assert_eq!(issues.len(), 2);
        assert_eq!(issues[0].parameter, "source");
        assert_eq!(issues[1].parameter, "destination");
    }

    #[test]
    fn test_detects_vague_search_descriptors() {
        let mut params = HashMap::new();
        params.insert("path".to_string(), SemanticValue::String(".".to_string()));
        params.insert("name".to_string(), SemanticValue::String("*.log".to_string()));

        let action = CommandAction::new(SupportedCommand::Find, params);
        let entities = vec![];

        let issues = PlaceholderGuard::check("find the old files in @path{.}", &action, &entities).unwrap();
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].parameter, "name");
        assert!(issues[0].question.contains("old files"));
    }

    #[test]
    fn test_detects_thing_looking_for_earlier() {
        let mut params = HashMap::new();
        params.insert("path".to_string(), SemanticValue::String(".".to_string()));
        params.insert("name".to_string(), SemanticValue::String("thing I was looking for earlier".to_string()));

        let action = CommandAction::new(SupportedCommand::Find, params);
        let entities = vec![];

        let issues = PlaceholderGuard::check("search for the thing I was looking for earlier in @path{.}", &action, &entities).unwrap();
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].parameter, "name");
        assert!(issues[0].question.contains("looking for"));
    }

    #[test]
    fn test_preserves_explicit_typed_entity() {
        let mut params = HashMap::new();
        params.insert("source".to_string(), SemanticValue::String("./it".to_string()));
        params.insert("destination".to_string(), SemanticValue::String("./backup".to_string()));

        let action = CommandAction::new(SupportedCommand::Copy, params);
        let entities = vec![
            Entity {
                kind: EntityKind::Path,
                raw_value: "./it".to_string(),
                resolved_value: "./it".to_string(),
            },
            Entity {
                kind: EntityKind::Path,
                raw_value: "./backup".to_string(),
                resolved_value: "./backup".to_string(),
            },
        ];

        let issues = PlaceholderGuard::check("copy @path{./it} to @path{./backup}", &action, &entities);
        assert!(issues.is_none());
    }

    #[test]
    fn test_allows_legitimate_find_with_extension() {
        let mut params = HashMap::new();
        params.insert("path".to_string(), SemanticValue::String("src".to_string()));
        params.insert("name".to_string(), SemanticValue::String("*.rs".to_string()));

        let action = CommandAction::new(SupportedCommand::Find, params);
        let entities = vec![
            Entity {
                kind: EntityKind::Path,
                raw_value: "src".to_string(),
                resolved_value: "src".to_string(),
            },
        ];

        let issues = PlaceholderGuard::check("find rust files in @path{src}", &action, &entities);
        assert!(issues.is_none());
    }

    #[test]
    fn test_detects_minimal_copy_prompt() {
        let params = HashMap::new();
        let action = CommandAction::new(SupportedCommand::Copy, params);
        let entities = vec![];

        let issues = PlaceholderGuard::check("copy", &action, &entities).unwrap();
        assert_eq!(issues.len(), 2);
        assert_eq!(issues[0].parameter, "source");
        assert_eq!(issues[1].parameter, "destination");
    }

    #[test]
    fn test_detects_mkdir_current_directory() {
        let mut params = HashMap::new();
        params.insert("path".to_string(), SemanticValue::String(".".to_string()));

        let action = CommandAction::new(SupportedCommand::Mkdir, params);
        let entities = vec![];

        let issues = PlaceholderGuard::check("make a folder for the project in @path{.}", &action, &entities).unwrap();
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].parameter, "path");
        assert!(issues[0].question.contains("project directory"));
    }

    #[test]
    fn test_detects_empty_prompt() {
        let action = CommandAction::new(SupportedCommand::List, HashMap::new());
        let entities = vec![];

        let issues = PlaceholderGuard::check("", &action, &entities).unwrap();
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].parameter, "command");
    }

    #[test]
    fn test_detects_dot_prompt() {
        let action = CommandAction::new(SupportedCommand::ChangeDirectory, HashMap::new());
        let entities = vec![];

        let issues = PlaceholderGuard::check(".", &action, &entities).unwrap();
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].parameter, "action");
    }

    #[test]
    fn test_detects_files_i_need() {
        let mut params = HashMap::new();
        params.insert("path".to_string(), SemanticValue::String(".".to_string()));
        params.insert("name".to_string(), SemanticValue::String("*.txt".to_string()));

        let action = CommandAction::new(SupportedCommand::Find, params);
        let entities = vec![];

        let issues = PlaceholderGuard::check("find the files I need in @path{.}", &action, &entities).unwrap();
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].parameter, "name");
        assert!(issues[0].question.contains("files i need"));
    }

    #[test]
    fn test_detects_everything_important() {
        let mut params = HashMap::new();
        params.insert("path".to_string(), SemanticValue::String(".".to_string()));
        params.insert("name".to_string(), SemanticValue::String("*.txt".to_string()));

        let action = CommandAction::new(SupportedCommand::Find, params);
        let entities = vec![];

        let issues = PlaceholderGuard::check("find everything important in @path{.}", &action, &entities).unwrap();
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].parameter, "name");
        assert!(issues[0].question.contains("everything important"));
    }

    #[test]
    fn test_preserves_explicit_entity_named_it() {
        let mut params = HashMap::new();
        params.insert("source".to_string(), SemanticValue::String("it".to_string()));
        params.insert("destination".to_string(), SemanticValue::String("backup".to_string()));

        let action = CommandAction::new(SupportedCommand::Move, params);
        let entities = vec![
            Entity {
                kind: EntityKind::Path,
                raw_value: "it".to_string(),
                resolved_value: "it".to_string(),
            },
        ];

        let issues = PlaceholderGuard::check("move @path{it} to backup", &action, &entities);
        assert!(issues.is_none());
    }

    #[test]
    fn test_detects_delete_unnecessary_files() {
        let mut params = HashMap::new();
        params.insert("path".to_string(), SemanticValue::String("unnecessary_files".to_string()));

        let action = CommandAction::new(SupportedCommand::Remove, params);
        let entities = vec![];

        let issues = PlaceholderGuard::check("delete the unnecessary files", &action, &entities).unwrap();
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].parameter, "path");
        assert!(issues[0].question.contains("ambiguous"));
    }

    #[test]
    fn test_detects_minimal_delete_prompt() {
        let mut params = HashMap::new();
        params.insert("path".to_string(), SemanticValue::String("foo".to_string()));

        let action = CommandAction::new(SupportedCommand::Remove, params);
        let entities = vec![];

        let issues = PlaceholderGuard::check("delete", &action, &entities).unwrap();
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].parameter, "path");
    }

    #[test]
    fn test_allows_delete_with_explicit_entity() {
        let mut params = HashMap::new();
        params.insert("path".to_string(), SemanticValue::String("build".to_string()));
        params.insert("recursive".to_string(), SemanticValue::Boolean(true));

        let action = CommandAction::new(SupportedCommand::Remove, params);
        let entities = vec![
            Entity {
                kind: EntityKind::Path,
                raw_value: "build".to_string(),
                resolved_value: "build".to_string(),
            },
        ];

        let issues = PlaceholderGuard::check("delete @path{build} recursively", &action, &entities);
        assert!(issues.is_none());
    }
}

