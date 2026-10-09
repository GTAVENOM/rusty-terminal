pub mod capability;
pub mod command_enum;
pub mod commands;
pub mod parameter;
pub mod schema;
pub mod spec;

#[allow(unused_imports)]
pub use capability::{Capability, CapabilitySet};
pub use command_enum::SupportedCommand;
#[allow(unused_imports)]
pub use parameter::{ParameterSpec, ParameterType};
#[allow(unused_imports)]
pub use spec::{BuildError, BuiltinAction, CommandBuilder, CommandSpec, ExecutionTarget};

use commands::{
    CatSpec, ChangeDirSpec, ChmodSpec, CopySpec, FindSpec, GitSpec, GrepSpec, ListSpec, MkdirSpec,
    MoveSpec, PwdSpec, RemoveSpec, TouchSpec,
};
use std::collections::HashMap;

pub struct CommandRegistry {
    specs: HashMap<SupportedCommand, Box<dyn CommandSpec>>,
}

impl CommandRegistry {
    pub fn new() -> Self {
        Self {
            specs: HashMap::new(),
        }
    }

    /// Initializes a registry pre-loaded with all standard commands.
    pub fn default_registry() -> Self {
        let mut reg = Self::new();
        reg.register(Box::new(ListSpec::new()));
        reg.register(Box::new(FindSpec::new()));
        reg.register(Box::new(CopySpec::new()));
        reg.register(Box::new(MoveSpec::new()));
        reg.register(Box::new(MkdirSpec::new()));
        reg.register(Box::new(ChangeDirSpec::new()));
        reg.register(Box::new(GrepSpec::new()));
        reg.register(Box::new(RemoveSpec::new()));
        reg.register(Box::new(CatSpec::new()));
        reg.register(Box::new(TouchSpec::new()));
        reg.register(Box::new(ChmodSpec::new()));
        reg.register(Box::new(PwdSpec::new()));
        reg.register(Box::new(GitSpec::new()));
        reg
    }

    pub fn register(&mut self, spec: Box<dyn CommandSpec>) {
        self.specs.insert(spec.command(), spec);
    }

    pub fn get(&self, cmd: SupportedCommand) -> Option<&dyn CommandSpec> {
        self.specs.get(&cmd).map(|b| b.as_ref())
    }

    #[allow(dead_code)]
    pub fn get_by_name(&self, name: &str) -> Option<&dyn CommandSpec> {
        SupportedCommand::from_str(name).and_then(|cmd| self.get(cmd))
    }

    pub fn all_specs(&self) -> Vec<&dyn CommandSpec> {
        self.specs.values().map(|b| b.as_ref()).collect()
    }

    /// Generates the dynamic Ollama JSON Schema from all registered commands.
    pub fn generate_json_schema(&self) -> serde_json::Value {
        let specs = self.all_specs();
        schema::generate_command_json_schema(&specs)
    }

    /// Generates the system prompt describing available capabilities, parameter descriptions,
    /// dynamic examples from CommandSpec, and strict outcome rules.
    pub fn generate_system_prompt(&self, os: &str) -> String {
        let mut prompt = format!(
            "You are an AI terminal assistant on {os}. \
            Your task is to parse natural language user requests into a typed action with semantic parameters.\n\n\
            Available actions:\n"
        );

        for spec in self.all_specs() {
            prompt.push_str(&format!("\n### {}\n{}\n", spec.command().as_str(), spec.description()));
            prompt.push_str("Parameters:\n");
            for p in spec.parameters() {
                prompt.push_str(&format!("  - {}: {}\n", p.name, p.description));
            }
            let examples = spec.examples();
            if !examples.is_empty() {
                prompt.push_str("Examples:\n");
                for ex in examples {
                    prompt.push_str(&format!("  - {}\n", ex));
                }
            }
        }

        prompt.push_str(
            "\nRules & Guidance:\n\
            1. Only use actions from the available list, or return 'unsupported' or 'clarify'.\n\
            2. UNSUPPORTED: If the user's requested operation cannot be represented by one of the registered capabilities, you MUST return action = 'unsupported' with an explanation in 'reason'. Unsupported intent must NEVER be silently transformed into an unrelated supported action. Never approximate unsupported requests using find, grep, mkdir, or any other action.\n\
               Examples of unsupported actions:\n\
               - \"install Firefox\" -> action = \"unsupported\"\n\
               - \"what is today's weather?\" -> action = \"unsupported\"\n\
               - \"open Google Chrome\" -> action = \"unsupported\"\n\
               - \"start a Minecraft server\" -> action = \"unsupported\"\n\
               - \"send an email\" -> action = \"unsupported\"\n\
               - \"play music on Spotify\" -> action = \"unsupported\"\n\
            3. CLARIFY: Pronoun & ambiguity handling. Use 'clarify' whenever critical information is missing, or when the request contains ambiguous pronouns or placeholder references without antecedents (such as 'it', 'this', 'that', 'there', 'them', 'somewhere safe', 'usual place', 'the file', 'the folder') and no specific path is given via typed entities (@path{...}).\n\
               - NEVER hallucinate placeholder parameter values (e.g. source: \"it\", source: \"this file\", destination: \"safe place\", destination: \"usual place\", or destination: \"there\").\n\
               - When a search request uses vague descriptors without concrete criteria (such as 'the old files', 'the files I need', 'everything important', 'thing I was looking for') and no specific extension or filename is specified, you MUST return action = 'clarify'. NEVER invent or guess extensions like '*.log' or '*.txt'.\n\
               - Examples of clarification requests:\n\
                 * \"copy this somewhere safe\" -> action = \"clarify\", question = \"Which file would you like to copy, and where would you like to copy it?\"\n\
                 * \"move it to the backup folder\" -> action = \"clarify\", question = \"Which file or folder does 'it' refer to?\"\n\
                 * \"find the old files\" -> action = \"clarify\", question = \"What file pattern or age criteria are you looking for?\"\n\
                 * \"put this there\" -> action = \"clarify\", question = \"Which file or folder would you like to move, and to what destination?\"\n\
                 * \"move the file to the usual place\" -> action = \"clarify\", question = \"Which file would you like to move, and what is the destination path?\"\n\
               Do NOT clarify if reasonable defaults exist (e.g. 'find python files' defaults to search path '.').\n\
            4. SEMANTIC PARAMETERS ONLY (PREVENT SHELL SYNTAX LEAKAGE):\n\
               - Do NOT construct shell expressions or flags inside parameter values (e.g. never output '**/*.py', 'find ./dir', 'grep -i').\n\
               - The model specifies WHAT to find; the command builder decides HOW it is executed.\n\
               - When searching in a directory for a file pattern, set 'path' to the directory (e.g. 'src') and 'name' to the pattern (e.g. '*.py'), NEVER combine them like 'src/*.py'.\n\
               - Preserves spaces in filenames as clean strings without quotes or backslashes (e.g. 'hello world').\n\
            5. Path conventions: Use '.' for the current directory or 'this directory'. Use '~' for home directory. Use '/' for the filesystem root directory (e.g. 'in /' or 'in root' -> path = '/'). NEVER output '/root' when the user refers to the root filesystem '/'. Preserve relative directory and file names exactly as requested.\n\
            6. Pattern matching: Whenever a programming language, file extension, or pattern is mentioned (e.g. 'python files' -> name: '*.py', 'rust files' -> name: '*.rs', 'json files' -> name: '*.json', 'log files' -> name: '*.log'), you MUST output 'name': '*.ext'. Only omit 'name' if the user asks for all files generally without any language, extension, or pattern.\n\
            7. Parameter Completeness: You MUST output all parameters implied or requested by the user. Specifically:\n\
                - If the user asks to change directory, cd, navigate, or switch folders/directories -> action = \"change_directory\", \"path\": target\n\
                - If the user asks to search for words, text, code, patterns, TODO, or content INSIDE files -> action = \"grep\", \"pattern\": text, \"recursive\": true. NEVER use \"find\" to search for words, text, or code inside files\n\
                - If the user asks for line numbers or mentions 'showing line numbers' when searching -> action = \"grep\", \"line_numbers\": true\n\
                - If the user asks to show or list hidden files or dotfiles in a directory -> action = \"list\", \"all\": true\n\
               - If the user mentions hidden files, dotfiles, or all files -> you MUST include \"all\": true\n\
               - If the user mentions detailed/long listing -> you MUST include \"long\": true\n\
               - If the user mentions file extensions or names (e.g. python, rust, log) -> you MUST include \"name\": \"*.ext\"\n\
               - If the user mentions directory depth or levels (e.g. 'at most 2 directories deep') -> you MUST include \"max_depth\": N\n\
               - If the user mentions case-insensitivity, ignoring capitalization, case-agnostic, or regardless of case -> you MUST include \"ignore_case\": true\n\
               - If the user mentions recursive search, recursive copy, or directory deletion -> you MUST include \"recursive\": true\n\
               - If the user mentions nested directories, creating parent folders, or 'directories in between' -> you MUST include \"parents\": true\n\
               - If the user asks to view, cat, or display a file -> action = \"cat\"\n\
               - If the user asks for first N lines -> action = \"cat\", \"head\": N\n\
               - If the user asks for last N lines -> action = \"cat\", \"tail\": N\n\
               - If the user asks to create an empty file or touch a file -> action = \"touch\"\n\
               - If the user mentions making a file executable or changing permissions -> action = \"chmod\", \"mode\": \"+x\"\n\
               - If the user asks for current working directory or 'where am I' -> action = \"pwd\"\n\
               - If the user specifies a file extension, filename pattern, or wildcard (e.g. 'python files' -> name: '*.py', 'rust files' -> name: '*.rs', '*.txt files') -> action = \"find\" (NEVER use \"list\" when a file extension or pattern is requested)\n\
               - If the user asks to list, show, or display files in a directory, or asks for files sorted by time or size -> action = \"list\" (NEVER use \"find\" for listing or sorting a directory)\n\
               - If the user asks for files sorted by time, date, or modification -> action = \"list\", \"sort_by_time\": true. Keep \"reverse\": false (newest first) unless user explicitly asks for \"oldest first\"\n\
               - If the user asks for files sorted by size -> action = \"list\", \"sort_by_size\": true. Keep \"reverse\": false (largest first) unless user explicitly asks for \"smallest first\"\n\
               - NEVER set \"reverse\": true unless the user explicitly requests reverse, reversed, oldest first, or smallest first\n\
               - If the user asks for git operations (status, diff, log, commit, add, branch, switch, pull, push) -> action = \"git\"\n\
               - If the user asks to delete, remove, trash, or erase a file or directory -> action = \"remove\"\n\
               - If the user asks to delete a directory or delete recursively -> action = \"remove\", \"recursive\": true\n\
               - If the user mentions force deleting or deleting without confirmation -> action = \"remove\", \"force\": true\n\
               NEVER omit parameters that the user explicitly asked for.\n\
            8. Quoted Strings & Literal Arguments:\n\
               - Text enclosed in quotes (e.g. \"hello && goodbye\", \"foo; bar\", \"test | demo\") is a LITERAL directory, file, or search pattern name.\n\
               - Do NOT reject requests as unsupported command chaining simply because a quoted filename contains '&&', ';', or '|'. These are literal argument strings, not shell operators."
        );

        prompt
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ir::value::SemanticValue;
    use crate::ollama::models::ActionResponseRaw;

    #[test]
    fn test_mkdir_builder_preserves_single_argument_for_spaces() {
        let registry = CommandRegistry::default_registry();
        let spec = registry.get(SupportedCommand::Mkdir).unwrap();

        let mut params = HashMap::new();
        params.insert("path".to_string(), SemanticValue::String("hello world".to_string()));
        params.insert("parents".to_string(), SemanticValue::Boolean(false));

        let target = spec.builder().build_execution_target(&params).unwrap();
        match target {
            ExecutionTarget::Process { executable, argv } => {
                assert_eq!(executable, "mkdir");
                assert_eq!(argv.len(), 1);
                assert_eq!(argv[0], "hello world");
            }
            _ => panic!("Expected Process target"),
        }
    }

    #[test]
    fn test_mkdir_builder_with_parents() {
        let registry = CommandRegistry::default_registry();
        let spec = registry.get(SupportedCommand::Mkdir).unwrap();

        let mut params = HashMap::new();
        params.insert("path".to_string(), SemanticValue::String("foo/bar/baz".to_string()));
        params.insert("parents".to_string(), SemanticValue::Boolean(true));

        let target = spec.builder().build_execution_target(&params).unwrap();
        match target {
            ExecutionTarget::Process { executable, argv } => {
                assert_eq!(executable, "mkdir");
                assert_eq!(argv, vec!["-p", "foo/bar/baz"]);
            }
            _ => panic!("Expected Process target"),
        }
    }

    #[test]
    fn test_find_builder_arguments() {
        let registry = CommandRegistry::default_registry();
        let spec = registry.get(SupportedCommand::Find).unwrap();

        let mut params = HashMap::new();
        params.insert("path".to_string(), SemanticValue::String("/home/user".to_string()));
        params.insert("name".to_string(), SemanticValue::String("*.py".to_string()));
        params.insert("file_type".to_string(), SemanticValue::String("file".to_string()));
        params.insert("max_depth".to_string(), SemanticValue::Integer(3));

        let target = spec.builder().build_execution_target(&params).unwrap();
        match target {
            ExecutionTarget::Process { executable, argv } => {
                assert_eq!(executable, "find");
                assert_eq!(argv, vec!["/home/user", "-maxdepth", "3", "-type", "f", "-name", "*.py"]);
            }
            _ => panic!("Expected Process target"),
        }
    }

    #[test]
    fn test_list_builder_arguments() {
        let registry = CommandRegistry::default_registry();
        let spec = registry.get(SupportedCommand::List).unwrap();

        // 1. Standard ls -l
        let mut params = HashMap::new();
        params.insert("path".to_string(), SemanticValue::String("src".to_string()));
        let target = spec.builder().build_execution_target(&params).unwrap();
        match target {
            ExecutionTarget::Process { executable, argv } => {
                assert_eq!(executable, "ls");
                assert_eq!(argv, vec!["-l", "src"]);
            }
            _ => panic!("Expected Process target"),
        }

        // 2. ls -la (all files)
        let mut params_all = HashMap::new();
        params_all.insert("all".to_string(), SemanticValue::Boolean(true));
        let target_all = spec.builder().build_execution_target(&params_all).unwrap();
        match target_all {
            ExecutionTarget::Process { executable, argv } => {
                assert_eq!(executable, "ls");
                assert_eq!(argv, vec!["-la", "."]);
            }
            _ => panic!("Expected Process target"),
        }

        // 3. ls -lat (all files sorted by time)
        let mut params_time = HashMap::new();
        params_time.insert("all".to_string(), SemanticValue::Boolean(true));
        params_time.insert("sort_by_time".to_string(), SemanticValue::Boolean(true));
        let target_time = spec.builder().build_execution_target(&params_time).unwrap();
        match target_time {
            ExecutionTarget::Process { executable, argv } => {
                assert_eq!(executable, "ls");
                assert_eq!(argv, vec!["-lat", "."]);
            }
            _ => panic!("Expected Process target"),
        }

        // 4. ls -lSr (sorted by size, reversed)
        let mut params_size = HashMap::new();
        params_size.insert("sort_by_size".to_string(), SemanticValue::Boolean(true));
        params_size.insert("reverse".to_string(), SemanticValue::Boolean(true));
        let target_size = spec.builder().build_execution_target(&params_size).unwrap();
        match target_size {
            ExecutionTarget::Process { executable, argv } => {
                assert_eq!(executable, "ls");
                assert_eq!(argv, vec!["-lSr", "."]);
            }
            _ => panic!("Expected Process target"),
        }
    }

    #[test]
    fn test_copy_builder_arguments() {
        let registry = CommandRegistry::default_registry();
        let spec = registry.get(SupportedCommand::Copy).unwrap();

        let mut params = HashMap::new();
        params.insert("source".to_string(), SemanticValue::String("my file.txt".to_string()));
        params.insert("destination".to_string(), SemanticValue::String("backup dir".to_string()));
        params.insert("recursive".to_string(), SemanticValue::Boolean(true));

        let target = spec.builder().build_execution_target(&params).unwrap();
        match target {
            ExecutionTarget::Process { executable, argv } => {
                assert_eq!(executable, "cp");
                assert_eq!(argv, vec!["-R", "my file.txt", "backup dir"]);
            }
            _ => panic!("Expected Process target"),
        }
    }

    #[test]
    fn test_grep_builder_arguments() {
        let registry = CommandRegistry::default_registry();
        let spec = registry.get(SupportedCommand::Grep).unwrap();

        let mut params = HashMap::new();
        params.insert("pattern".to_string(), SemanticValue::String("TODO".to_string()));
        params.insert("path".to_string(), SemanticValue::String("src".to_string()));
        params.insert("recursive".to_string(), SemanticValue::Boolean(true));
        params.insert("ignore_case".to_string(), SemanticValue::Boolean(true));
        params.insert("line_numbers".to_string(), SemanticValue::Boolean(true));

        let target = spec.builder().build_execution_target(&params).unwrap();
        match target {
            ExecutionTarget::Process { executable, argv } => {
                assert_eq!(executable, "grep");
                assert_eq!(argv, vec!["-R", "-i", "-n", "TODO", "src"]);
            }
            _ => panic!("Expected Process target"),
        }
    }

    #[test]
    fn test_change_dir_builtin_target() {
        let registry = CommandRegistry::default_registry();
        let spec = registry.get(SupportedCommand::ChangeDirectory).unwrap();

        let mut params = HashMap::new();
        params.insert("path".to_string(), SemanticValue::String("/var/log".to_string()));

        let target = spec.builder().build_execution_target(&params).unwrap();
        match target {
            ExecutionTarget::Builtin(BuiltinAction::ChangeDirectory { target_path }) => {
                assert_eq!(target_path, "/var/log");
            }
            _ => panic!("Expected Builtin ChangeDirectory target"),
        }
    }

    #[test]
    fn test_remove_builder_arguments() {
        let registry = CommandRegistry::default_registry();
        let spec = registry.get(SupportedCommand::Remove).unwrap();

        // 1. Single file deletion
        let mut params = HashMap::new();
        params.insert("path".to_string(), SemanticValue::String("temp.txt".to_string()));
        let target = spec.builder().build_execution_target(&params).unwrap();
        match target {
            ExecutionTarget::Process { executable, argv } => {
                assert_eq!(executable, "rm");
                assert_eq!(argv, vec!["temp.txt"]);
            }
            _ => panic!("Expected Process target"),
        }

        // 2. Recursive directory deletion
        let mut params_rec = HashMap::new();
        params_rec.insert("path".to_string(), SemanticValue::String("temp_dir".to_string()));
        params_rec.insert("recursive".to_string(), SemanticValue::Boolean(true));
        let target_rec = spec.builder().build_execution_target(&params_rec).unwrap();
        match target_rec {
            ExecutionTarget::Process { executable, argv } => {
                assert_eq!(executable, "rm");
                assert_eq!(argv, vec!["-r", "temp_dir"]);
            }
            _ => panic!("Expected Process target"),
        }

        // 3. Force recursive deletion (-rf)
        let mut params_rf = HashMap::new();
        params_rf.insert("path".to_string(), SemanticValue::String("build".to_string()));
        params_rf.insert("recursive".to_string(), SemanticValue::Boolean(true));
        params_rf.insert("force".to_string(), SemanticValue::Boolean(true));
        let target_rf = spec.builder().build_execution_target(&params_rf).unwrap();
        match target_rf {
            ExecutionTarget::Process { executable, argv } => {
                assert_eq!(executable, "rm");
                assert_eq!(argv, vec!["-rf", "build"]);
            }
            _ => panic!("Expected Process target"),
        }
    }

    #[test]
    fn test_cat_builder_arguments() {
        let registry = CommandRegistry::default_registry();
        let spec = registry.get(SupportedCommand::Cat).unwrap();

        // 1. Regular cat
        let mut params = HashMap::new();
        params.insert("path".to_string(), SemanticValue::String("README.md".to_string()));
        let target = spec.builder().build_execution_target(&params).unwrap();
        match target {
            ExecutionTarget::Process { executable, argv } => {
                assert_eq!(executable, "cat");
                assert_eq!(argv, vec!["README.md"]);
            }
            _ => panic!("Expected Process target"),
        }

        // 2. cat with line numbers (-n)
        let mut params_n = HashMap::new();
        params_n.insert("path".to_string(), SemanticValue::String("main.rs".to_string()));
        params_n.insert("number_lines".to_string(), SemanticValue::Boolean(true));
        let target_n = spec.builder().build_execution_target(&params_n).unwrap();
        match target_n {
            ExecutionTarget::Process { executable, argv } => {
                assert_eq!(executable, "cat");
                assert_eq!(argv, vec!["-n", "main.rs"]);
            }
            _ => panic!("Expected Process target"),
        }

        // 3. head -n 10
        let mut params_head = HashMap::new();
        params_head.insert("path".to_string(), SemanticValue::String("log.txt".to_string()));
        params_head.insert("head".to_string(), SemanticValue::Integer(10));
        let target_head = spec.builder().build_execution_target(&params_head).unwrap();
        match target_head {
            ExecutionTarget::Process { executable, argv } => {
                assert_eq!(executable, "head");
                assert_eq!(argv, vec!["-n", "10", "log.txt"]);
            }
            _ => panic!("Expected Process target"),
        }

        // 4. tail -n 20
        let mut params_tail = HashMap::new();
        params_tail.insert("path".to_string(), SemanticValue::String("log.txt".to_string()));
        params_tail.insert("tail".to_string(), SemanticValue::Integer(20));
        let target_tail = spec.builder().build_execution_target(&params_tail).unwrap();
        match target_tail {
            ExecutionTarget::Process { executable, argv } => {
                assert_eq!(executable, "tail");
                assert_eq!(argv, vec!["-n", "20", "log.txt"]);
            }
            _ => panic!("Expected Process target"),
        }

        // 5. head/tail with 0 falls back to cat
        let mut params_zero = HashMap::new();
        params_zero.insert("path".to_string(), SemanticValue::String("file.txt".to_string()));
        params_zero.insert("head".to_string(), SemanticValue::Integer(0));
        params_zero.insert("tail".to_string(), SemanticValue::Integer(0));
        let target_zero = spec.builder().build_execution_target(&params_zero).unwrap();
        match target_zero {
            ExecutionTarget::Process { executable, argv } => {
                assert_eq!(executable, "cat");
                assert_eq!(argv, vec!["file.txt"]);
            }
            _ => panic!("Expected Process target"),
        }
    }

    #[test]
    fn test_touch_builder_arguments() {
        let registry = CommandRegistry::default_registry();
        let spec = registry.get(SupportedCommand::Touch).unwrap();

        let mut params = HashMap::new();
        params.insert("path".to_string(), SemanticValue::String("notes.txt".to_string()));
        let target = spec.builder().build_execution_target(&params).unwrap();
        match target {
            ExecutionTarget::Process { executable, argv } => {
                assert_eq!(executable, "touch");
                assert_eq!(argv, vec!["notes.txt"]);
            }
            _ => panic!("Expected Process target"),
        }
    }

    #[test]
    fn test_chmod_builder_arguments() {
        let registry = CommandRegistry::default_registry();
        let spec = registry.get(SupportedCommand::Chmod).unwrap();

        // 1. Single file chmod +x
        let mut params = HashMap::new();
        params.insert("path".to_string(), SemanticValue::String("run.sh".to_string()));
        params.insert("mode".to_string(), SemanticValue::String("+x".to_string()));
        let target = spec.builder().build_execution_target(&params).unwrap();
        match target {
            ExecutionTarget::Process { executable, argv } => {
                assert_eq!(executable, "chmod");
                assert_eq!(argv, vec!["+x", "run.sh"]);
            }
            _ => panic!("Expected Process target"),
        }

        // 2. Recursive chmod -R 755
        let mut params_r = HashMap::new();
        params_r.insert("path".to_string(), SemanticValue::String("scripts".to_string()));
        params_r.insert("mode".to_string(), SemanticValue::String("755".to_string()));
        params_r.insert("recursive".to_string(), SemanticValue::Boolean(true));
        let target_r = spec.builder().build_execution_target(&params_r).unwrap();
        match target_r {
            ExecutionTarget::Process { executable, argv } => {
                assert_eq!(executable, "chmod");
                assert_eq!(argv, vec!["-R", "755", "scripts"]);
            }
            _ => panic!("Expected Process target"),
        }
    }

    #[test]
    fn test_pwd_builder_arguments() {
        let registry = CommandRegistry::default_registry();
        let spec = registry.get(SupportedCommand::Pwd).unwrap();

        let params = HashMap::new();
        let target = spec.builder().build_execution_target(&params).unwrap();
        match target {
            ExecutionTarget::Process { executable, argv } => {
                assert_eq!(executable, "pwd");
                assert!(argv.is_empty());
            }
            _ => panic!("Expected Process target"),
        }
    }

    #[test]
    fn test_git_builder_arguments() {
        let registry = CommandRegistry::default_registry();
        let spec = registry.get(SupportedCommand::Git).unwrap();

        // 1. git status
        let mut params_status = HashMap::new();
        params_status.insert("subcommand".to_string(), SemanticValue::String("status".to_string()));
        let target_status = spec.builder().build_execution_target(&params_status).unwrap();
        match target_status {
            ExecutionTarget::Process { executable, argv } => {
                assert_eq!(executable, "git");
                assert_eq!(argv, vec!["status"]);
            }
            _ => panic!("Expected Process target"),
        }

        // 2. git diff --staged
        let mut params_diff = HashMap::new();
        params_diff.insert("subcommand".to_string(), SemanticValue::String("diff".to_string()));
        params_diff.insert("staged".to_string(), SemanticValue::Boolean(true));
        let target_diff = spec.builder().build_execution_target(&params_diff).unwrap();
        match target_diff {
            ExecutionTarget::Process { executable, argv } => {
                assert_eq!(executable, "git");
                assert_eq!(argv, vec!["diff", "--staged"]);
            }
            _ => panic!("Expected Process target"),
        }

        // 3. git log -n 5
        let mut params_log = HashMap::new();
        params_log.insert("subcommand".to_string(), SemanticValue::String("log".to_string()));
        params_log.insert("limit".to_string(), SemanticValue::Integer(5));
        let target_log = spec.builder().build_execution_target(&params_log).unwrap();
        match target_log {
            ExecutionTarget::Process { executable, argv } => {
                assert_eq!(executable, "git");
                assert_eq!(argv, vec!["log", "-n", "5"]);
            }
            _ => panic!("Expected Process target"),
        }

        // 4. git add -A
        let mut params_add = HashMap::new();
        params_add.insert("subcommand".to_string(), SemanticValue::String("add".to_string()));
        params_add.insert("all".to_string(), SemanticValue::Boolean(true));
        let target_add = spec.builder().build_execution_target(&params_add).unwrap();
        match target_add {
            ExecutionTarget::Process { executable, argv } => {
                assert_eq!(executable, "git");
                assert_eq!(argv, vec!["add", "-A"]);
            }
            _ => panic!("Expected Process target"),
        }

        // 5. git commit -m "fix bug"
        let mut params_commit = HashMap::new();
        params_commit.insert("subcommand".to_string(), SemanticValue::String("commit".to_string()));
        params_commit.insert("target".to_string(), SemanticValue::String("fix bug".to_string()));
        let target_commit = spec.builder().build_execution_target(&params_commit).unwrap();
        match target_commit {
            ExecutionTarget::Process { executable, argv } => {
                assert_eq!(executable, "git");
                assert_eq!(argv, vec!["commit", "-m", "fix bug"]);
            }
            _ => panic!("Expected Process target"),
        }
    }

    #[test]
    fn test_action_response_raw_into_action_ir() {
        // 1. Unsupported
        let raw_unsupported = ActionResponseRaw {
            action: "unsupported".to_string(),
            parameters: None,
            reason: Some("Cannot install software".to_string()),
            question: None,
        };
        let ir1 = raw_unsupported.into_action_ir().unwrap();
        assert_eq!(
            ir1,
            crate::ir::ActionIR::Unsupported {
                reason: "Cannot install software".to_string()
            }
        );

        // 2. Clarify
        let raw_clarify = ActionResponseRaw {
            action: "clarify".to_string(),
            parameters: None,
            reason: None,
            question: Some("Which folder?".to_string()),
        };
        let ir2 = raw_clarify.into_action_ir().unwrap();
        assert_eq!(
            ir2,
            crate::ir::ActionIR::Clarify {
                question: "Which folder?".to_string()
            }
        );

        // 3. Execute
        let mut raw_params = HashMap::new();
        raw_params.insert("path".to_string(), serde_json::json!("test_dir"));
        let raw_execute = ActionResponseRaw {
            action: "mkdir".to_string(),
            parameters: Some(raw_params),
            reason: None,
            question: None,
        };
        let ir3 = raw_execute.into_action_ir().unwrap();
        match ir3 {
            crate::ir::ActionIR::Execute(cmd) => {
                assert_eq!(cmd.command, SupportedCommand::Mkdir);
                assert_eq!(cmd.parameters.get("path").unwrap().as_str(), Some("test_dir"));
            }
            _ => panic!("Expected Execute variant"),
        }
    }

    #[test]
    fn test_dynamic_json_schema_structure() {
        let registry = CommandRegistry::default_registry();
        let schema = registry.generate_json_schema();
        let any_of = schema.get("anyOf").and_then(|v| v.as_array()).expect("Must have anyOf");

        // 13 commands + unsupported + clarify = 15 variants
        assert_eq!(any_of.len(), 15);

        // Check that every command variant enforces additionalProperties: false
        for variant in any_of {
            assert_eq!(variant.get("additionalProperties"), Some(&serde_json::json!(false)));
        }
    }

    #[test]
    fn test_system_prompt_includes_examples() {
        let registry = CommandRegistry::default_registry();
        let prompt = registry.generate_system_prompt("macos");
        println!("=== SYSTEM PROMPT ===\n{}\n=====================", prompt);

        assert!(prompt.contains("find Python files"));
        assert!(prompt.contains("show hidden files"));
        assert!(prompt.contains("search recursively for TODO"));
        assert!(prompt.contains("UNSUPPORTED:"));
        assert!(prompt.contains("CLARIFY:"));
        assert!(prompt.contains("SEMANTIC PARAMETERS ONLY"));
    }
}
