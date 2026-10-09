use rustyline::completion::{Completer, Pair};
use rustyline::highlight::Highlighter;
use rustyline::hint::Hinter;
use rustyline::validate::Validator;
use rustyline::{Context, Helper, Result as RlResult};
use std::fs;
use std::path::{Path, PathBuf};

/// Custom Completer for Rusty Terminal supporting:
/// 1. Entity tag completion: `@` or `@p` -> `@path{`, `@url{`.
/// 2. In-entity filesystem path completion: `@path{src/` -> files and directories.
///    - Directories append `/` so users can drill down.
///    - Files append `}` to automatically close the entity tag.
/// 3. Bare filesystem path completion when entering paths directly.
/// 4. Common commands in interactive prompt mode.
#[derive(Debug, Default, Clone)]
pub struct PathCompleter {
    pub is_parameter_mode: bool,
}

impl PathCompleter {
    pub fn new(is_parameter_mode: bool) -> Self {
        Self { is_parameter_mode }
    }

    /// Internal completion implementation callable directly in unit tests without a full rustyline Context.
    pub fn complete_internal(&self, line: &str, pos: usize) -> (usize, Vec<Pair>) {
        let up_to_cursor = if pos <= line.len() {
            &line[..pos]
        } else {
            line
        };

        // 1. Check if we are inside an unclosed `@path{` entity
        if let Some((start_idx, inside_prefix)) = find_unclosed_path_entity(up_to_cursor) {
            let already_has_closing_brace = line[pos..].starts_with('}');
            let candidates = complete_filesystem_path(inside_prefix, true, already_has_closing_brace);
            return (start_idx, candidates);
        }

        // 2. Check if user is typing an entity tag like `@` or `@p`
        if let Some((start_idx, tag_prefix)) = find_entity_tag_prefix(up_to_cursor) {
            let candidates = complete_entity_tag(tag_prefix);
            if !candidates.is_empty() {
                return (start_idx, candidates);
            }
        }

        // 3. Bare path completion: if in parameter mode or token looks like a path/filename
        let last_word_start = up_to_cursor
            .rfind(|c: char| c.is_whitespace() || c == '\'' || c == '"')
            .map(|idx| idx + 1)
            .unwrap_or(0);
        let token = &up_to_cursor[last_word_start..];

        if self.is_parameter_mode || is_path_like(token) {
            let candidates = complete_filesystem_path(token, false, false);
            if !candidates.is_empty() {
                return (last_word_start, candidates);
            }
        }

        // 4. In interactive shell mode at the start of a command, complete top-level keywords
        if !self.is_parameter_mode && last_word_start == 0 {
            let candidates = complete_command_keywords(token);
            if !candidates.is_empty() {
                return (0, candidates);
            }
        }

        (pos, Vec::new())
    }
}

impl Completer for PathCompleter {
    type Candidate = Pair;

    fn complete(
        &self,
        line: &str,
        pos: usize,
        _ctx: &Context<'_>,
    ) -> RlResult<(usize, Vec<Pair>)> {
        Ok(self.complete_internal(line, pos))
    }
}

use rustyline::hint::HistoryHinter;
use std::borrow::Cow;

/// Combined Helper implementing rustyline's Helper, Completer, Hinter, Highlighter, Validator.
pub struct RustyHelper {
    pub completer: PathCompleter,
    pub hinter: HistoryHinter,
}

impl RustyHelper {
    pub fn new(is_parameter_mode: bool) -> Self {
        Self {
            completer: PathCompleter::new(is_parameter_mode),
            hinter: HistoryHinter {},
        }
    }
}

impl Helper for RustyHelper {}

impl Completer for RustyHelper {
    type Candidate = Pair;

    fn complete(
        &self,
        line: &str,
        pos: usize,
        ctx: &Context<'_>,
    ) -> RlResult<(usize, Vec<Pair>)> {
        self.completer.complete(line, pos, ctx)
    }
}

impl Hinter for RustyHelper {
    type Hint = String;

    fn hint(&self, line: &str, pos: usize, ctx: &Context<'_>) -> Option<Self::Hint> {
        if self.completer.is_parameter_mode {
            return None;
        }
        self.hinter.hint(line, pos, ctx)
    }
}

impl Highlighter for RustyHelper {
    fn highlight_hint<'h>(&self, hint: &'h str) -> Cow<'h, str> {
        Cow::Owned(format!("\x1b[2;90m{}\x1b[0m", hint))
    }

    fn highlight<'l>(&self, line: &'l str, _pos: usize) -> Cow<'l, str> {
        Cow::Owned(highlight_syntax(line))
    }

    fn highlight_char(&self, _line: &str, _pos: usize, _forced: rustyline::highlight::CmdKind) -> bool {
        true
    }
}

impl Validator for RustyHelper {}

/// Real-time syntax highlighter for natural language prompts, entity tags, and shell passthroughs.
pub fn highlight_syntax(line: &str) -> String {
    if line.is_empty() {
        return String::new();
    }

    // 1. Direct shell passthrough: !<cmd> or $ <cmd>
    if let Some(cmd) = line.strip_prefix('!') {
        let mut out = String::from("\x1b[1;35m!\x1b[0m");
        out.push_str(&highlight_shell_line(cmd));
        return out;
    }
    if let Some(cmd) = line.strip_prefix("$ ") {
        let mut out = String::from("\x1b[1;35m$ \x1b[0m");
        out.push_str(&highlight_shell_line(cmd));
        return out;
    }

    // 2. Tokenize prompt for entities, strings, keywords, numbers, and flags
    let mut out = String::new();
    let chars: Vec<char> = line.chars().collect();
    let n = chars.len();
    let mut i = 0;

    while i < n {
        let loop_start_i = i;

        // Entity tag: @path{...}, @url{...}, or typing prefix like @, @p, @path
        if chars[i] == '@' {
            let remaining: String = chars[i..].iter().collect();
            if remaining.starts_with("@path{") {
                out.push_str("\x1b[1;33m@path{\x1b[0m\x1b[33m");
                i += 6;
                let mut closed = false;
                while i < n {
                    if chars[i] == '}' {
                        out.push_str("\x1b[0m\x1b[1;33m}\x1b[0m");
                        i += 1;
                        closed = true;
                        break;
                    }
                    out.push(chars[i]);
                    i += 1;
                }
                if !closed {
                    out.push_str("\x1b[0m");
                }
                continue;
            } else if remaining.starts_with("@url{") {
                out.push_str("\x1b[1;36m@url{\x1b[0m\x1b[36m");
                i += 5;
                let mut closed = false;
                while i < n {
                    if chars[i] == '}' {
                        out.push_str("\x1b[0m\x1b[1;36m}\x1b[0m");
                        i += 1;
                        closed = true;
                        break;
                    }
                    out.push(chars[i]);
                    i += 1;
                }
                if !closed {
                    out.push_str("\x1b[0m");
                }
                continue;
            } else {
                // Typing prefix for entity tag (e.g. @, @p, @path) or bare @
                let mut tag_len = 1;
                while i + tag_len < n
                    && !chars[i + tag_len].is_whitespace()
                    && chars[i + tag_len] != '{'
                    && chars[i + tag_len] != '}'
                    && chars[i + tag_len] != '"'
                    && chars[i + tag_len] != '\''
                {
                    tag_len += 1;
                }
                let prefix: String = chars[i..i + tag_len].iter().collect();
                if "@path".starts_with(&prefix) || prefix.starts_with("@path") {
                    out.push_str("\x1b[1;33m");
                    out.push_str(&prefix);
                    out.push_str("\x1b[0m");
                } else if "@url".starts_with(&prefix) || prefix.starts_with("@url") {
                    out.push_str("\x1b[1;36m");
                    out.push_str(&prefix);
                    out.push_str("\x1b[0m");
                } else {
                    out.push_str("\x1b[1;33m");
                    out.push_str(&prefix);
                    out.push_str("\x1b[0m");
                }
                i += tag_len;
                continue;
            }
        }

        // Quoted string literal
        if chars[i] == '"' || chars[i] == '\'' {
            let quote = chars[i];
            out.push_str("\x1b[32m");
            out.push(quote);
            i += 1;
            while i < n {
                let c = chars[i];
                out.push(c);
                i += 1;
                if c == quote {
                    break;
                }
            }
            out.push_str("\x1b[0m");
            continue;
        }

        // Whitespace preservation
        if chars[i].is_whitespace() {
            out.push(chars[i]);
            i += 1;
            continue;
        }

        // Regular word / token
        let start = i;
        while i < n && !chars[i].is_whitespace() && chars[i] != '"' && chars[i] != '\'' && chars[i] != '@' {
            i += 1;
        }
        let token: String = chars[start..i].iter().collect();

        if !token.is_empty() {
            if is_registered_keyword(&token) {
                out.push_str("\x1b[1;32m");
                out.push_str(&token);
                out.push_str("\x1b[0m");
            } else if token.starts_with('-') && token.len() > 1 {
                out.push_str("\x1b[36m");
                out.push_str(&token);
                out.push_str("\x1b[0m");
            } else if token.chars().all(|c| c.is_ascii_digit()) {
                out.push_str("\x1b[35m");
                out.push_str(&token);
                out.push_str("\x1b[0m");
            } else {
                out.push_str(&token);
            }
        }

        // Universal progress safeguard: ensure `i` strictly advances on every iteration
        if i <= loop_start_i {
            out.push(chars[i]);
            i += 1;
        }
    }

    out
}

/// Highlights command line following shell passthrough (! or $).
fn highlight_shell_line(cmd: &str) -> String {
    let mut out = String::new();
    let trimmed = cmd.trim_start();
    let leading_spaces = &cmd[..cmd.len() - trimmed.len()];
    out.push_str(leading_spaces);

    let mut parts = trimmed.splitn(2, char::is_whitespace);
    if let Some(first_word) = parts.next() {
        out.push_str("\x1b[1;36m");
        out.push_str(first_word);
        out.push_str("\x1b[0m");
    }
    if let Some(rest) = parts.next() {
        out.push(' ');
        out.push_str(&highlight_syntax(rest));
    }
    out
}

/// Checks whether a token is an action/capability keyword to highlight.
fn is_registered_keyword(token: &str) -> bool {
    matches!(
        token.to_lowercase().as_str(),
        "find"
            | "list"
            | "copy"
            | "move"
            | "delete"
            | "remove"
            | "grep"
            | "mkdir"
            | "cat"
            | "touch"
            | "chmod"
            | "git"
            | "cd"
            | "help"
            | "clear"
            | "exit"
            | "quit"
            | "ls"
            | "explain"
    )
}

/// Finds an unclosed `@path{` before the cursor.
/// Returns `Some((start_index_of_path_content, path_prefix))` if inside `@path{...`.
fn find_unclosed_path_entity(up_to_cursor: &str) -> Option<(usize, &str)> {
    let tag = "@path{";
    if let Some(tag_pos) = up_to_cursor.rfind(tag) {
        let content_start = tag_pos + tag.len();
        let content = &up_to_cursor[content_start..];
        // If there's a closing '}' after this tag, then this entity is already closed.
        if !content.contains('}') {
            return Some((content_start, content));
        }
    }
    None
}

/// Checks if user is typing an `@...` entity prefix (e.g. `@`, `@p`, `@path`).
fn find_entity_tag_prefix(up_to_cursor: &str) -> Option<(usize, &str)> {
    let last_word_start = up_to_cursor
        .rfind(|c: char| c.is_whitespace() || c == '\'' || c == '"')
        .map(|idx| idx + 1)
        .unwrap_or(0);
    let token = &up_to_cursor[last_word_start..];
    if token.starts_with('@') && !token.contains('{') {
        Some((last_word_start, token))
    } else {
        None
    }
}

/// Completes `@` or `@p` to supported entity tags.
fn complete_entity_tag(prefix: &str) -> Vec<Pair> {
    const TAGS: &[&str] = &["@path{", "@url{"];
    TAGS.iter()
        .filter(|tag| tag.starts_with(prefix))
        .map(|tag| Pair {
            display: tag.to_string(),
            replacement: tag.to_string(),
        })
        .collect()
}

/// Checks whether a token looks like a filesystem path.
fn is_path_like(token: &str) -> bool {
    token.starts_with('.')
        || token.starts_with('/')
        || token.starts_with('~')
        || token.contains('/')
}

/// Resolves lookup directory and prefix for filesystem completion.
fn resolve_lookup_dir(raw_prefix: &str) -> (PathBuf, String, String) {
    let (parent_dir_str, file_prefix) = if let Some(last_slash) = raw_prefix.rfind('/') {
        let (dir, file) = raw_prefix.split_at(last_slash + 1);
        (dir.to_string(), file.to_string())
    } else {
        (String::new(), raw_prefix.to_string())
    };

    let resolved_path = if parent_dir_str.is_empty() {
        PathBuf::from(".")
    } else if parent_dir_str == "~/" || parent_dir_str == "~" {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
        PathBuf::from(home)
    } else if let Some(rest) = parent_dir_str.strip_prefix("~/") {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
        Path::new(&home).join(rest)
    } else {
        PathBuf::from(&parent_dir_str)
    };

    (resolved_path, parent_dir_str, file_prefix)
}

/// Scans directory and returns matching filesystem entries as `Pair`s.
fn complete_filesystem_path(
    prefix: &str,
    inside_entity: bool,
    already_has_closing_brace: bool,
) -> Vec<Pair> {
    let (lookup_dir, parent_display, file_prefix) = resolve_lookup_dir(prefix);
    let mut pairs = Vec::new();

    let entries = match fs::read_dir(&lookup_dir) {
        Ok(e) => e,
        Err(_) => return pairs,
    };

    let mut matched_entries = Vec::new();

    for entry_res in entries.flatten() {
        let file_name = entry_res.file_name().to_string_lossy().to_string();

        // Skip hidden files unless prefix explicitly begins with '.'
        if file_name.starts_with('.') && !file_prefix.starts_with('.') {
            continue;
        }

        if file_name.starts_with(&file_prefix) {
            let is_dir = entry_res.file_type().map(|ft| ft.is_dir()).unwrap_or(false);
            matched_entries.push((file_name, is_dir));
        }
    }

    // Sort alphabetically (directories first, then files)
    matched_entries.sort_by(|(a_name, a_dir), (b_name, b_dir)| {
        match (a_dir, b_dir) {
            (true, false) => std::cmp::Ordering::Less,
            (false, true) => std::cmp::Ordering::Greater,
            _ => a_name.cmp(b_name),
        }
    });

    for (file_name, is_dir) in matched_entries {
        if is_dir {
            let replacement = format!("{}{}/", parent_display, file_name);
            let display = format!("{}/", file_name);
            pairs.push(Pair {
                display,
                replacement,
            });
        } else if inside_entity {
            let replacement = if already_has_closing_brace {
                format!("{}{}", parent_display, file_name)
            } else {
                format!("{}{}}}", parent_display, file_name)
            };
            let display = format!("{}}}", file_name);
            pairs.push(Pair {
                display,
                replacement,
            });
        } else {
            let replacement = format!("{}{}", parent_display, file_name);
            let display = file_name;
            pairs.push(Pair {
                display,
                replacement,
            });
        }
    }

    pairs
}

/// Completes top-level interactive shell keywords and system binaries from PATH.
fn complete_command_keywords(prefix: &str) -> Vec<Pair> {
    const KEYWORDS: &[&str] = &[
        "find", "list", "copy", "move", "mkdir", "change_directory", "grep",
        "help", "clear", "exit", "quit",
    ];

    let mut pairs: Vec<Pair> = KEYWORDS
        .iter()
        .filter(|kw| kw.starts_with(prefix))
        .map(|kw| Pair {
            display: kw.to_string(),
            replacement: format!("{} ", kw),
        })
        .collect();

    // Also complete system binaries from PATH if prefix is not empty
    if !prefix.is_empty() {
        let mut seen: std::collections::HashSet<String> = pairs.iter().map(|p| p.display.clone()).collect();
        if let Ok(path_var) = std::env::var("PATH") {
            for dir in path_var.split(':') {
                let dir_path = Path::new(dir);
                if let Ok(entries) = fs::read_dir(dir_path) {
                    for entry in entries.flatten() {
                        let name = entry.file_name().to_string_lossy().to_string();
                        if name.starts_with(prefix) && !seen.contains(&name) {
                            seen.insert(name.clone());
                            pairs.push(Pair {
                                display: name.clone(),
                                replacement: format!("{} ", name),
                            });
                            if pairs.len() >= 50 {
                                break;
                            }
                        }
                    }
                }
                if pairs.len() >= 50 {
                    break;
                }
            }
        }
    }

    pairs.sort_by(|a, b| a.display.cmp(&b.display));
    pairs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_completes_entity_tag_at_symbol() {
        let completer = PathCompleter::new(false);
        let (start, candidates) = completer.complete_internal("copy @", 6);
        assert_eq!(start, 5);
        let displays: Vec<String> = candidates.into_iter().map(|c| c.display).collect();
        assert!(displays.contains(&"@path{".to_string()));
        assert!(displays.contains(&"@url{".to_string()));
    }

    #[test]
    fn test_completes_entity_tag_prefix_p() {
        let completer = PathCompleter::new(false);
        let (start, candidates) = completer.complete_internal("copy @p", 7);
        assert_eq!(start, 5);
        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0].replacement, "@path{");
    }

    #[test]
    fn test_completes_directory_with_slash_inside_path() {
        let completer = PathCompleter::new(false);
        let (start, candidates) = completer.complete_internal("copy @path{sr", 13);
        assert_eq!(start, 11);
        let has_src_dir = candidates
            .iter()
            .any(|c| c.replacement == "src/" && c.display == "src/");
        assert!(has_src_dir);
    }

    #[test]
    fn test_completes_files_inside_path_with_closing_brace() {
        let completer = PathCompleter::new(false);
        let (start, candidates) = completer.complete_internal("copy @path{Cargo.", 17);
        assert_eq!(start, 11);
        let toml_candidate = candidates
            .iter()
            .find(|c| c.display == "Cargo.toml}");
        assert!(toml_candidate.is_some());
        assert_eq!(toml_candidate.unwrap().replacement, "Cargo.toml}");
    }

    #[test]
    fn test_completes_subdirectories_inside_src() {
        let completer = PathCompleter::new(false);
        let (start, candidates) = completer.complete_internal("find files in @path{src/va", 26);
        assert_eq!(start, 20);
        let val_dir = candidates
            .iter()
            .find(|c| c.replacement == "src/validation/");
        assert!(val_dir.is_some());
        assert_eq!(val_dir.unwrap().display, "validation/");
    }

    #[test]
    fn test_completes_bare_path_in_parameter_mode() {
        let completer = PathCompleter::new(true);
        let (start, candidates) = completer.complete_internal("Cargo.", 6);
        assert_eq!(start, 0);
        let toml_candidate = candidates
            .iter()
            .find(|c| c.display == "Cargo.toml");
        assert!(toml_candidate.is_some());
        assert_eq!(toml_candidate.unwrap().replacement, "Cargo.toml");
    }

    #[test]
    fn test_completes_keywords_in_shell_mode() {
        let completer = PathCompleter::new(false);
        let (start, candidates) = completer.complete_internal("cop", 3);
        assert_eq!(start, 0);
        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0].display, "copy");
        assert_eq!(candidates[0].replacement, "copy ");
    }

    #[test]
    fn test_does_not_double_closing_brace() {
        let completer = PathCompleter::new(false);
        // User is editing: "copy @path{Cargo.t} to backup" with cursor at pos 18
        let line = "copy @path{Cargo.t} to backup";
        let (start, candidates) = completer.complete_internal(line, 18);
        assert_eq!(start, 11);
        let toml = candidates.iter().find(|c| c.display == "Cargo.toml}");
        assert!(toml.is_some());
        // Since line[18..] starts with '}', replacement should be without '}'
        assert_eq!(toml.unwrap().replacement, "Cargo.toml");
    }

    #[test]
    fn test_multiple_entities_in_same_line() {
        let completer = PathCompleter::new(false);
        // First entity is closed, second is open: "copy @path{src/main.rs} to @path{do"
        let line = "copy @path{src/main.rs} to @path{do";
        let (start, candidates) = completer.complete_internal(line, line.len());
        assert_eq!(start, 33);
        let docs = candidates.iter().find(|c| c.display == "docs/");
        assert!(docs.is_some());
        assert_eq!(docs.unwrap().replacement, "docs/");
    }

    #[test]
    fn test_hidden_files_filter() {
        let completer = PathCompleter::new(false);
        // Prefix with '.' should find .gitignore
        let (_, dot_candidates) = completer.complete_internal("copy @path{.", 12);
        assert!(dot_candidates.iter().any(|c| c.display.starts_with(".git")));

        // Prefix without '.' should NOT contain .gitignore or .git
        let (_, clean_candidates) = completer.complete_internal("copy @path{C", 12);
        assert!(!clean_candidates.iter().any(|c| c.display.starts_with('.')));
    }

    #[test]
    fn test_completes_system_binaries() {
        let completer = PathCompleter::new(false);
        // "carg" should complete to "cargo " if cargo is in PATH
        let (_, candidates) = completer.complete_internal("carg", 4);
        assert!(candidates.iter().any(|c| c.display == "cargo"));
    }

    fn strip_ansi(s: &str) -> String {
        let mut result = String::new();
        let mut inside_esc = false;
        for c in s.chars() {
            if c == '\x1b' {
                inside_esc = true;
            } else if inside_esc {
                if c == 'm' {
                    inside_esc = false;
                }
            } else {
                result.push(c);
            }
        }
        result
    }

    #[test]
    fn test_highlight_syntax_preserves_characters() {
        let test_cases = [
            "@",
            "@p",
            "@path",
            "@path{",
            "@url",
            "@url{",
            "copy @",
            "copy @p",
            "@@@@",
            "user@example.com",
            "!git status",
            "$ cargo check",
            "list all files in @path{src/main.rs}",
            "find . -name \"*.rs\" -maxdepth 2",
            "delete file @path{test.txt}",
            "copy @path{Cargo.toml} to @path{backup/}",
            "grep 'fn main' in @path{src/}",
            "incomplete entity @path{src/",
            "",
            "   just spaces   ",
        ];

        for input in test_cases {
            let highlighted = highlight_syntax(input);
            let stripped = strip_ansi(&highlighted);
            assert_eq!(stripped, input, "Failed to preserve string for: {}", input);
        }
    }

    #[test]
    fn test_highlight_at_symbol_does_not_freeze() {
        // Specifically test the exact scenarios where user types @ in interactive prompt
        let at_alone = highlight_syntax("@");
        assert!(at_alone.contains('@'));

        let at_p = highlight_syntax("@p");
        assert!(at_p.contains("@p"));

        let copy_at = highlight_syntax("copy @");
        assert!(copy_at.contains('@'));

        let multi_at = highlight_syntax("@@@");
        assert!(multi_at.contains("@@@"));
    }

    #[test]
    fn test_highlight_syntax_colors_entities_and_shell() {
        let shell = highlight_syntax("!git status");
        assert!(shell.contains("\x1b[1;35m!\x1b[0m"));
        assert!(shell.contains("\x1b[1;36mgit\x1b[0m"));

        let entity = highlight_syntax("copy @path{src/main.rs} to backup");
        assert!(entity.contains("\x1b[1;33m@path{\x1b[0m"));
        assert!(entity.contains("\x1b[33msrc/main.rs\x1b[0m"));
        assert!(entity.contains("\x1b[1;33m}\x1b[0m"));
        assert!(entity.contains("\x1b[1;32mcopy\x1b[0m"));
    }

    #[test]
    fn test_highlight_syntax_colors_explain() {
        let explain = highlight_syntax("explain find all rust files");
        assert!(explain.contains("\x1b[1;32mexplain\x1b[0m"));
    }
}
