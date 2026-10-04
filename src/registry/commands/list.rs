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
                    "Whether to include hidden files (files and directories starting with a dot '.'). Set all = true whenever the user mentions 'hidden', 'hidden files', 'all files', 'dotfiles', or files matching '.*'. Otherwise set all = false. Example: 'show all hidden files' -> all = true, 'list dotfiles' -> all = true.",
                ),
                ParameterSpec::optional(
                    "long",
                    ParameterType::Boolean,
                    Some(SemanticValue::Boolean(true)),
                    "Whether to show detailed attributes (permissions, owner, size, timestamps). Defaults to true for standard listings (ls -l or ls -la). Set long = false ONLY if the user explicitly requests a brief, simple, or name-only listing (e.g. 'simple list', 'just names'). Otherwise set long = true. Example: 'simple listing' -> long = false.",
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
            "\"list files in src\" -> path = \"src\", all = false, long = true",
            "\"show hidden files\" -> all = true",
            "\"show all hidden files in this directory\" -> path = \".\", all = true, long = true",
            "\"list dotfiles in home\" -> path = \"~\", all = true",
            "\"simple list of files\" -> path = \".\", long = false",
        ]
    }
}
