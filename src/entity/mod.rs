#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EntityKind {
    Path,
    Url,
    Custom(String),
}

impl EntityKind {
    pub fn from_str(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "path" => Self::Path,
            "url" => Self::Url,
            other => Self::Custom(other.to_string()),
        }
    }

    pub fn as_str(&self) -> &str {
        match self {
            Self::Path => "path",
            Self::Url => "url",
            Self::Custom(s) => s.as_str(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entity {
    pub kind: EntityKind,
    pub raw_value: String,
    pub resolved_value: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedPrompt {
    pub original_prompt: String,
    pub processed_prompt: String,
    pub entities: Vec<Entity>,
}

/// Deterministically parses `@kind{value}` syntax with explicit curly brace delimiters.
/// Resolves path entities (e.g., expanding `~` to home directory) and produces a clean
/// natural language string for the LLM along with the structured list of resolved entities.
pub fn parse_and_resolve_entities(input: &str) -> ResolvedPrompt {
    let mut entities = Vec::new();
    let mut processed = String::new();
    let chars: Vec<char> = input.chars().collect();
    let len = chars.len();
    let mut i = 0;

    while i < len {
        if chars[i] == '@' {
            // Check if followed by identifier and '{'
            let mut j = i + 1;
            while j < len && (chars[j].is_alphanumeric() || chars[j] == '_' || chars[j] == '-') {
                j += 1;
            }

            if j > i + 1 && j < len && chars[j] == '{' {
                let kind_str: String = chars[i + 1..j].iter().collect();
                let val_start = j + 1;
                // Find closing '}'
                let mut brace_depth = 1;
                let mut k = val_start;
                while k < len && brace_depth > 0 {
                    if chars[k] == '{' {
                        brace_depth += 1;
                    } else if chars[k] == '}' {
                        brace_depth -= 1;
                    }
                    if brace_depth == 0 {
                        break;
                    }
                    k += 1;
                }

                if k < len && chars[k] == '}' {
                    let raw_val: String = chars[val_start..k].iter().collect();
                    let kind = EntityKind::from_str(&kind_str);

                    let resolved_val = match &kind {
                        EntityKind::Path => crate::validation::resolve_path(&raw_val),
                        _ => raw_val.clone(),
                    };

                    entities.push(Entity {
                        kind,
                        raw_value: raw_val,
                        resolved_value: resolved_val.clone(),
                    });

                    // In the processed prompt, insert the resolved string directly
                    processed.push_str(&resolved_val);
                    i = k + 1;
                    continue;
                }
            }
        }

        processed.push(chars[i]);
        i += 1;
    }

    ResolvedPrompt {
        original_prompt: input.to_string(),
        processed_prompt: processed,
        entities,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_path_with_spaces() {
        let input = "find Python files in @path{/Users/me/My Projects}";
        let res = parse_and_resolve_entities(input);

        assert_eq!(res.entities.len(), 1);
        assert_eq!(res.entities[0].kind, EntityKind::Path);
        assert_eq!(res.entities[0].raw_value, "/Users/me/My Projects");
        assert_eq!(res.entities[0].resolved_value, "/Users/me/My Projects");
        assert_eq!(res.processed_prompt, "find Python files in /Users/me/My Projects");
    }

    #[test]
    fn test_parse_path_with_tilde() {
        let input = "list files in @path{~/Projects}";
        let res = parse_and_resolve_entities(input);

        assert_eq!(res.entities.len(), 1);
        assert_eq!(res.entities[0].kind, EntityKind::Path);
        assert_eq!(res.entities[0].raw_value, "~/Projects");
        if let Ok(home) = std::env::var("HOME") {
            let expected = format!("{}/Projects", home.trim_end_matches('/'));
            assert_eq!(res.entities[0].resolved_value, expected);
        }
    }

    #[test]
    fn test_parse_multiple_entities() {
        let input = "copy @path{src/main.rs} to @path{backup/main.rs}";
        let res = parse_and_resolve_entities(input);

        assert_eq!(res.entities.len(), 2);
        assert_eq!(res.entities[0].raw_value, "src/main.rs");
        assert_eq!(res.entities[1].raw_value, "backup/main.rs");
        assert_eq!(res.processed_prompt, "copy src/main.rs to backup/main.rs");
    }

    #[test]
    fn test_parse_unclosed_brace_ignored() {
        let input = "email me at @path{unclosed/path";
        let res = parse_and_resolve_entities(input);

        assert_eq!(res.entities.len(), 0);
        assert_eq!(res.processed_prompt, input);
    }
}
