use crate::ir::value::SemanticValue;
use crate::registry::capability::{Capability, CapabilitySet};
use crate::registry::command_enum::SupportedCommand;
use crate::registry::parameter::{ParameterSpec, ParameterType};
use crate::registry::spec::{BuildError, CommandBuilder, CommandSpec, ExecutionTarget};
use std::collections::HashMap;

pub struct FindSpec {
    parameters: Vec<ParameterSpec>,
}

impl FindSpec {
    pub fn new() -> Self {
        Self {
            parameters: vec![
                ParameterSpec::optional(
                    "name",
                    ParameterType::String,
                    None,
                    "Filename pattern or wildcard to match (e.g. '*.py' for Python, '*.rs' for Rust, '*.txt' for text, '*.log'). You MUST set 'name' to '*.ext' whenever a language or file extension is mentioned (e.g. 'python files' -> '*.py', 'rust files' -> '*.rs', 'json files' -> '*.json').",
                ),
                ParameterSpec::optional(
                    "path",
                    ParameterType::Path,
                    Some(SemanticValue::String(".".to_string())),
                    "Starting directory path to search from. Defaults to '.' (current directory).",
                ),
                ParameterSpec::optional(
                    "max_depth",
                    ParameterType::Integer,
                    None,
                    "Maximum directory traversal depth. Set max_depth whenever user specifies depth constraints, such as 'at most N directories deep', 'at most N levels deep', 'max depth N', 'N levels down', or 'subdirectories only'. Example: 'at most 2 directories deep' -> max_depth = 2.",
                ),
                ParameterSpec::optional(
                    "file_type",
                    ParameterType::Enum(vec![
                        "file".to_string(),
                        "directory".to_string(),
                        "any".to_string(),
                    ]),
                    Some(SemanticValue::String("any".to_string())),
                    "Whether to search for files or directories: 'file', 'directory', or 'any'.",
                ),
            ],
        }
    }
}

pub struct FindBuilder;

impl CommandBuilder for FindBuilder {
    fn build_execution_target(
        &self,
        params: &HashMap<String, SemanticValue>,
    ) -> Result<ExecutionTarget, BuildError> {
        let path = params
            .get("path")
            .and_then(|v| v.as_str())
            .unwrap_or(".");

        let mut argv = Vec::new();
        argv.push(path.to_string());

        if let Some(max_depth) = params.get("max_depth").and_then(|v| v.as_i64()) {
            argv.push("-maxdepth".to_string());
            argv.push(max_depth.to_string());
        }

        if let Some(file_type) = params.get("file_type").and_then(|v| v.as_str()) {
            match file_type {
                "file" => {
                    argv.push("-type".to_string());
                    argv.push("f".to_string());
                }
                "directory" => {
                    argv.push("-type".to_string());
                    argv.push("d".to_string());
                }
                _ => {}
            }
        }

        if let Some(name) = params.get("name").and_then(|v| v.as_str()) {
            argv.push("-name".to_string());
            argv.push(name.to_string());
        }

        Ok(ExecutionTarget::Process {
            executable: "find".to_string(),
            argv,
        })
    }
}

impl CommandSpec for FindSpec {
    fn command(&self) -> SupportedCommand {
        SupportedCommand::Find
    }

    fn description(&self) -> &'static str {
        "Searches recursively for files and directories by specific filename pattern, extension, or directory depth. Use 'find' whenever searching for specific file extensions or types (e.g. 'find python files', 'find all *.py files', 'find rust files'). Do NOT use 'find' for general listing of a directory without extensions or when sorting files by time or size (use 'list' instead)."
    }

    fn capabilities(&self) -> CapabilitySet {
        CapabilitySet::from_iter([Capability::FileSystemRead])
    }

    fn parameters(&self) -> &[ParameterSpec] {
        &self.parameters
    }

    fn builder(&self) -> Box<dyn CommandBuilder> {
        Box::new(FindBuilder)
    }

    fn examples(&self) -> &'static [&'static str] {
        &[
            "\"find Python files\" -> name = \"*.py\", path = \".\"",
            "\"find all Python files in .\" -> path = \".\", name = \"*.py\"",
            "\"find python files in src\" -> path = \"src\", name = \"*.py\"",
            "\"find all python files in this directory\" -> path = \".\", name = \"*.py\"",
            "\"find all rust files in src\" -> path = \"src\", name = \"*.rs\"",
            "\"find directories named node_modules\" -> file_type = \"directory\", name = \"node_modules\"",
            "\"find all directories named src in .\" -> path = \".\", file_type = \"directory\", name = \"src\"",
            "\"find files at most 2 directories deep under this directory\" -> path = \".\", max_depth = 2",
            "\"find files at most 2 directories deep under .\" -> path = \".\", max_depth = 2",
        ]
    }
}
