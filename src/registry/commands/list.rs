use crate::ir::value::SemanticValue;
use crate::registry::capability::{Capability, CapabilitySet};
use crate::registry::command_enum::SupportedCommand;
use crate::registry::parameter::{ParameterSpec, ParameterType};
use crate::registry::spec::{BuildError, CommandBuilder, CommandSpec, ExecutionTarget};
use std::collections::HashMap;

pub struct ListSpec {
    parameters: Vec<ParameterSpec>,
}

impl ListSpec {
    pub fn new() -> Self {
        Self {
            parameters: vec![
                ParameterSpec::optional(
                    "path",
                    ParameterType::Path,
                    Some(SemanticValue::String(".".to_string())),
                    "Directory path to inspect. Defaults to '.' (current directory).",
                ),
                ParameterSpec::optional(
                    "all",
                    ParameterType::Boolean,
                    Some(SemanticValue::Boolean(false)),
                    "Whether to show hidden files (files starting with a dot). Example: 'show hidden files' -> all = true.",
                ),
                ParameterSpec::optional(
                    "long",
                    ParameterType::Boolean,
                    Some(SemanticValue::Boolean(true)),
                    "Whether to show detailed attributes (permissions, size, timestamps). Example: 'show detailed information' -> long = true.",
                ),
            ],
        }
    }
}

pub struct ListBuilder;

impl CommandBuilder for ListBuilder {
    fn build_execution_target(
        &self,
        params: &HashMap<String, SemanticValue>,
    ) -> Result<ExecutionTarget, BuildError> {
        let path = params
            .get("path")
            .and_then(|v| v.as_str())
            .unwrap_or(".");

        let all = params
            .get("all")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        let long = params
            .get("long")
            .and_then(|v| v.as_bool())
            .unwrap_or(true);

        let mut argv = Vec::new();
        match (long, all) {
            (true, true) => argv.push("-la".to_string()),
            (true, false) => argv.push("-l".to_string()),
            (false, true) => argv.push("-a".to_string()),
            (false, false) => {}
        }
        argv.push(path.to_string());

        Ok(ExecutionTarget::Process {
            executable: "ls".to_string(),
            argv,
        })
    }
}

impl CommandSpec for ListSpec {
    fn command(&self) -> SupportedCommand {
        SupportedCommand::List
    }

    fn description(&self) -> &'static str {
        "Displays files and folders within a directory, with options for hidden items and detailed metadata."
    }

    fn capabilities(&self) -> CapabilitySet {
        CapabilitySet::from_iter([Capability::FileSystemRead])
    }

    fn parameters(&self) -> &[ParameterSpec] {
        &self.parameters
    }

    fn builder(&self) -> Box<dyn CommandBuilder> {
        Box::new(ListBuilder)
    }

    fn examples(&self) -> &'static [&'static str] {
        &[
            "\"show hidden files\" -> all = true",
            "\"show detailed information\" -> long = true",
            "\"list contents of src\" -> path = \"src\"",
            "\"show all files including hidden in home directory\" -> path = \"~\", all = true",
        ]
    }
}
