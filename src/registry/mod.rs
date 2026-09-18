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

use commands::{ChangeDirSpec, CopySpec, FindSpec, GrepSpec, ListSpec, MkdirSpec, MoveSpec};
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
               - \"delete all files in the current folder\" -> action = \"unsupported\"\n\
               - \"check git status\" -> action = \"unsupported\"\n\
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
            5. Path conventions: Use '.' for the current directory or 'this directory'. Use '~' for home directory. Preserve relative directory and file names exactly as requested.\n\
            6. Pattern matching: Only set the 'name' parameter if the user explicitly requests a filename pattern, extension, or specific file type (e.g. 'rust files' -> name: '*.rs', 'python files' -> name: '*.py'). If the user does not specify a filename, extension, or type, do NOT output 'name'.\n\
            7. Parameter Completeness: You MUST output all parameters implied or requested by the user. Specifically:\n\
               - If the user mentions hidden files -> you MUST include \"all\": true\n\
               - If the user mentions detailed/long listing -> you MUST include \"long\": true\n\
               - If the user mentions file extensions or names (e.g. python, rust, log) -> you MUST include \"name\": \"*.ext\"\n\
               - If the user mentions directory depth or levels -> you MUST include \"max_depth\": N\n\
               - If the user mentions case-insensitivity or ignoring capitalization -> you MUST include \"ignore_case\": true\n\
               - If the user mentions recursive search -> you MUST include \"recursive\": true\n\
               NEVER omit parameters that the user explicitly asked for."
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

        let target = spec.builder().build_execution_target(&params).unwrap();
        match target {
            ExecutionTarget::Process { executable, argv } => {
                assert_eq!(executable, "grep");
                assert_eq!(argv, vec!["-R", "-i", "TODO", "src"]);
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

        // 7 commands + unsupported + clarify = 9 variants
        assert_eq!(any_of.len(), 9);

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
