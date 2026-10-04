use crate::ir::value::SemanticValue;
use crate::registry::capability::{Capability, CapabilitySet};
use crate::registry::command_enum::SupportedCommand;
use crate::registry::parameter::{ParameterSpec, ParameterType};
use crate::registry::spec::{BuildError, CommandBuilder, CommandSpec, ExecutionTarget};
use std::collections::HashMap;

pub struct RemoveSpec {
    parameters: Vec<ParameterSpec>,
}

impl RemoveSpec {
    pub fn new() -> Self {
        Self {
            parameters: vec![
                ParameterSpec::required(
                    "path",
                    ParameterType::Path,
                    "The file or directory path to delete or remove.",
                ),
                ParameterSpec::optional(
                    "recursive",
                    ParameterType::Boolean,
                    Some(SemanticValue::Boolean(false)),
                    "Whether to remove directories and their contents recursively (rm -r). Set recursive = true when deleting a directory, folder, or 'everything inside'. Set recursive = false when deleting a single file.",
                ),
                ParameterSpec::optional(
                    "force",
                    ParameterType::Boolean,
                    Some(SemanticValue::Boolean(false)),
                    "Whether to ignore nonexistent files and never prompt (rm -f). Set force = true if user mentions 'force', 'forcefully', or 'without confirmation'. Otherwise set force = false.",
                ),
            ],
        }
    }
}

pub struct RemoveBuilder;

impl CommandBuilder for RemoveBuilder {
    fn build_execution_target(
        &self,
        params: &HashMap<String, SemanticValue>,
    ) -> Result<ExecutionTarget, BuildError> {
        let path = params
            .get("path")
            .and_then(|v| v.as_str())
            .ok_or_else(|| BuildError::MissingParameter("path".to_string()))?;

        let recursive = params
            .get("recursive")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        let force = params
            .get("force")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        let mut argv = Vec::new();
        if recursive && force {
            argv.push("-rf".to_string());
        } else if recursive {
            argv.push("-r".to_string());
        } else if force {
            argv.push("-f".to_string());
        }
        argv.push(path.to_string());

        Ok(ExecutionTarget::Process {
            executable: "rm".to_string(),
            argv,
        })
    }
}

impl CommandSpec for RemoveSpec {
    fn command(&self) -> SupportedCommand {
        SupportedCommand::Remove
    }

    fn description(&self) -> &'static str {
        "Deletes or removes files and directories from the filesystem. Use this for deleting, removing, or trashing files and folders."
    }

    fn capabilities(&self) -> CapabilitySet {
        CapabilitySet::from_iter([Capability::FileSystemDelete, Capability::FileSystemWrite])
    }

    fn parameters(&self) -> &[ParameterSpec] {
        &self.parameters
    }

    fn builder(&self) -> Box<dyn CommandBuilder> {
        Box::new(RemoveBuilder)
    }

    fn examples(&self) -> &'static [&'static str] {
        &[
            "\"delete file foo.txt\" -> path = \"foo.txt\"",
            "\"delete file test.txt\" -> path = \"test.txt\"",
            "\"remove directory build recursively\" -> path = \"build\", recursive = true",
            "\"delete folder temp and all its contents\" -> path = \"temp\", recursive = true",
            "\"force delete old.log\" -> path = \"old.log\", force = true",
        ]
    }
}
