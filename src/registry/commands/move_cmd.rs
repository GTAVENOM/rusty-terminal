use crate::ir::value::SemanticValue;
use crate::registry::capability::{Capability, CapabilitySet};
use crate::registry::command_enum::SupportedCommand;
use crate::registry::parameter::{ParameterSpec, ParameterType};
use crate::registry::spec::{BuildError, CommandBuilder, CommandSpec, ExecutionTarget};
use std::collections::HashMap;

pub struct MoveSpec {
    parameters: Vec<ParameterSpec>,
}

impl MoveSpec {
    pub fn new() -> Self {
        Self {
            parameters: vec![
                ParameterSpec::required(
                    "source",
                    ParameterType::Path,
                    "The existing file or directory path to move or rename.",
                ),
                ParameterSpec::required(
                    "destination",
                    ParameterType::Path,
                    "The destination directory or new name for the file/directory.",
                ),
            ],
        }
    }
}

pub struct MoveBuilder;

impl CommandBuilder for MoveBuilder {
    fn build_execution_target(
        &self,
        params: &HashMap<String, SemanticValue>,
    ) -> Result<ExecutionTarget, BuildError> {
        let source = params
            .get("source")
            .and_then(|v| v.as_str())
            .ok_or_else(|| BuildError::MissingParameter("source".to_string()))?;

        let destination = params
            .get("destination")
            .and_then(|v| v.as_str())
            .ok_or_else(|| BuildError::MissingParameter("destination".to_string()))?;

        let argv = vec![source.to_string(), destination.to_string()];

        Ok(ExecutionTarget::Process {
            executable: "mv".to_string(),
            argv,
        })
    }
}

impl CommandSpec for MoveSpec {
    fn command(&self) -> SupportedCommand {
        SupportedCommand::Move
    }

    fn description(&self) -> &'static str {
        "Moves or renames a file or directory from a source path to a destination path."
    }

    fn capabilities(&self) -> CapabilitySet {
        CapabilitySet::from_iter([Capability::FileSystemWrite])
    }

    fn parameters(&self) -> &[ParameterSpec] {
        &self.parameters
    }

    fn builder(&self) -> Box<dyn CommandBuilder> {
        Box::new(MoveBuilder)
    }

    fn examples(&self) -> &'static [&'static str] {
        &[
            "\"rename old.txt to new.txt\" -> source = \"old.txt\", destination = \"new.txt\"",
            "\"move document.pdf to Documents folder\" -> source = \"document.pdf\", destination = \"Documents\"",
        ]
    }
}
