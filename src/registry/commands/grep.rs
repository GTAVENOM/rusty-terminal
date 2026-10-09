use crate::ir::value::SemanticValue;
use crate::registry::capability::{Capability, CapabilitySet};
use crate::registry::command_enum::SupportedCommand;
use crate::registry::parameter::{ParameterSpec, ParameterType};
use crate::registry::spec::{BuildError, CommandBuilder, CommandSpec, ExecutionTarget};
use std::collections::HashMap;

pub struct GrepSpec {
    parameters: Vec<ParameterSpec>,
}

impl GrepSpec {
    pub fn new() -> Self {
        Self {
            parameters: vec![
                ParameterSpec::required(
                    "pattern",
                    ParameterType::String,
                    "The text, word, or substring to search for inside files. Example: 'search for TODO' -> pattern = 'TODO'.",
                ),
                ParameterSpec::optional(
                    "path",
                    ParameterType::Path,
                    Some(SemanticValue::String(".".to_string())),
                    "Target file or directory path to search within. Defaults to '.' (current directory).",
                ),
                ParameterSpec::optional(
                    "recursive",
                    ParameterType::Boolean,
                    Some(SemanticValue::Boolean(true)),
                    "Whether to search through all subdirectories recursively (-R). Defaults to true for directory searches. Set recursive = true whenever searching within a directory or when recursion is mentioned. Set recursive = false only when searching inside a single specified file.",
                ),
                ParameterSpec::optional(
                    "ignore_case",
                    ParameterType::Boolean,
                    Some(SemanticValue::Boolean(false)),
                    "Whether to ignore uppercase and lowercase distinctions (-i). Set ignore_case = true whenever the user mentions 'ignoring capitalization', 'case-insensitive', 'case-agnostic', 'ignore case', 'regardless of case', or 'no case'. Otherwise set ignore_case = false. Example: 'search for TODO ignoring capitalization' -> ignore_case = true.",
                ),
                ParameterSpec::optional(
                    "line_numbers",
                    ParameterType::Boolean,
                    Some(SemanticValue::Boolean(false)),
                    "Whether to print line numbers with output lines (-n). Set line_numbers = true whenever the user asks for line numbers or mentions 'showing line numbers', 'with line numbers', or 'line number'. Example: 'search for fn main showing line numbers' -> line_numbers = true.",
                ),
            ],
        }
    }
}

pub struct GrepBuilder;

impl CommandBuilder for GrepBuilder {
    fn build_execution_target(
        &self,
        params: &HashMap<String, SemanticValue>,
    ) -> Result<ExecutionTarget, BuildError> {
        let pattern = params
            .get("pattern")
            .and_then(|v| v.as_str())
            .ok_or_else(|| BuildError::MissingParameter("pattern".to_string()))?;

        let path = params
            .get("path")
            .and_then(|v| v.as_str())
            .unwrap_or(".");

        let recursive = params
            .get("recursive")
            .and_then(|v| v.as_bool())
            .unwrap_or(true);

        let ignore_case = params
            .get("ignore_case")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        let line_numbers = params
            .get("line_numbers")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        let mut argv = Vec::new();
        if recursive {
            argv.push("-R".to_string());
        }
        if ignore_case {
            argv.push("-i".to_string());
        }
        if line_numbers {
            argv.push("-n".to_string());
        }
        argv.push(pattern.to_string());
        argv.push(path.to_string());

        Ok(ExecutionTarget::Process {
            executable: "grep".to_string(),
            argv,
        })
    }
}

impl CommandSpec for GrepSpec {
    fn command(&self) -> SupportedCommand {
        SupportedCommand::Grep
    }

    fn description(&self) -> &'static str {
        "Searches inside file contents for matching words, text lines, or code patterns. Use this when searching WITHIN files, NOT for finding files by name."
    }

    fn capabilities(&self) -> CapabilitySet {
        CapabilitySet::from_iter([Capability::FileSystemRead])
    }

    fn parameters(&self) -> &[ParameterSpec] {
        &self.parameters
    }

    fn builder(&self) -> Box<dyn CommandBuilder> {
        Box::new(GrepBuilder)
    }

    fn examples(&self) -> &'static [&'static str] {
        &[
            "\"search recursively for TODO\" -> pattern = \"TODO\", recursive = true",
            "\"search for TODO in this directory ignoring capitalization\" -> pattern = \"TODO\", path = \".\", ignore_case = true",
            "\"search for fn main in src showing line numbers\" -> pattern = \"fn main\", path = \"src\", line_numbers = true",
            "\"case-insensitive search for error in log\" -> pattern = \"error\", path = \"log\", ignore_case = true",
            "\"find lines containing fn main in src\" -> pattern = \"fn main\", path = \"src\"",
        ]
    }
}
