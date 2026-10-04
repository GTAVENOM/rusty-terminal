use crate::ir::value::SemanticValue;
use crate::registry::capability::{Capability, CapabilitySet};
use crate::registry::command_enum::SupportedCommand;
use crate::registry::parameter::{ParameterSpec, ParameterType};
use crate::registry::spec::{BuildError, CommandBuilder, CommandSpec, ExecutionTarget};
use std::collections::HashMap;

pub struct CatSpec {
    parameters: Vec<ParameterSpec>,
}

impl CatSpec {
    pub fn new() -> Self {
        Self {
            parameters: vec![
                ParameterSpec::required(
                    "path",
                    ParameterType::Path,
                    "The file path to view or display contents of. Preserves spaces in filename intact.",
                ),
                ParameterSpec::optional(
                    "number_lines",
                    ParameterType::Boolean,
                    Some(SemanticValue::Boolean(false)),
                    "Whether to display line numbers (-n). Set number_lines = true if user mentions 'line numbers' or 'numbered lines'. Otherwise set number_lines = false.",
                ),
                ParameterSpec::optional(
                    "head",
                    ParameterType::Integer,
                    None,
                    "Number of lines to show from the beginning of the file (head -n N). Only set this if the user explicitly asks for the first/top N lines (e.g. 'first 10 lines' -> head = 10); omit or leave null otherwise.",
                ),
                ParameterSpec::optional(
                    "tail",
                    ParameterType::Integer,
                    None,
                    "Number of lines to show from the end of the file (tail -n N). Only set this if the user explicitly asks for the last/bottom N lines (e.g. 'last 20 lines' -> tail = 20); omit or leave null otherwise.",
                ),
            ],
        }
    }
}

pub struct CatBuilder;

impl CommandBuilder for CatBuilder {
    fn build_execution_target(
        &self,
        params: &HashMap<String, SemanticValue>,
    ) -> Result<ExecutionTarget, BuildError> {
        let path = params
            .get("path")
            .and_then(|v| v.as_str())
            .ok_or_else(|| BuildError::MissingParameter("path".to_string()))?;

        let number_lines = params
            .get("number_lines")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        let head = params.get("head").and_then(|v| v.as_i64()).filter(|&n| n > 0);
        let tail = params.get("tail").and_then(|v| v.as_i64()).filter(|&n| n > 0);

        let mut argv = Vec::new();

        if let Some(n) = head {
            argv.push("-n".to_string());
            argv.push(n.to_string());
            argv.push(path.to_string());
            Ok(ExecutionTarget::Process {
                executable: "head".to_string(),
                argv,
            })
        } else if let Some(n) = tail {
            argv.push("-n".to_string());
            argv.push(n.to_string());
            argv.push(path.to_string());
            Ok(ExecutionTarget::Process {
                executable: "tail".to_string(),
                argv,
            })
        } else {
            if number_lines {
                argv.push("-n".to_string());
            }
            argv.push(path.to_string());
            Ok(ExecutionTarget::Process {
                executable: "cat".to_string(),
                argv,
            })
        }
    }
}

impl CommandSpec for CatSpec {
    fn command(&self) -> SupportedCommand {
        SupportedCommand::Cat
    }

    fn description(&self) -> &'static str {
        "Displays the contents of a file, with options for line numbers, or viewing the first/last lines."
    }

    fn capabilities(&self) -> CapabilitySet {
        CapabilitySet::from_iter([Capability::FileSystemRead])
    }

    fn parameters(&self) -> &[ParameterSpec] {
        &self.parameters
    }

    fn builder(&self) -> Box<dyn CommandBuilder> {
        Box::new(CatBuilder)
    }

    fn examples(&self) -> &'static [&'static str] {
        &[
            "\"cat README.md\" -> path = \"README.md\"",
            "\"show contents of Cargo.toml\" -> path = \"Cargo.toml\"",
            "\"display main.rs with line numbers\" -> path = \"main.rs\", number_lines = true",
            "\"show first 20 lines of log.txt\" -> path = \"log.txt\", head = 20",
            "\"show last 50 lines of server.log\" -> path = \"server.log\", tail = 50",
        ]
    }
}
