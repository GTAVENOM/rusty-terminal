use crate::ir::value::SemanticValue;
use crate::registry::capability::{Capability, CapabilitySet};
use crate::registry::command_enum::SupportedCommand;
use crate::registry::parameter::{ParameterSpec, ParameterType};
use crate::registry::spec::{BuildError, BuiltinAction, CommandBuilder, CommandSpec, ExecutionTarget};
use std::collections::HashMap;

pub struct ChangeDirSpec {
    parameters: Vec<ParameterSpec>,
}

impl ChangeDirSpec {
    pub fn new() -> Self {
        Self {
            parameters: vec![ParameterSpec::required(
                "path",
                ParameterType::Path,
                "Target directory path to navigate into. Use '~' for home directory, '..' for parent directory, or relative/absolute directory path.",
            )],
        }
    }
}

pub struct ChangeDirBuilder;

impl CommandBuilder for ChangeDirBuilder {
    fn build_execution_target(
        &self,
        params: &HashMap<String, SemanticValue>,
    ) -> Result<ExecutionTarget, BuildError> {
        let path = params
            .get("path")
            .and_then(|v| v.as_str())
            .ok_or_else(|| BuildError::MissingParameter("path".to_string()))?;

        Ok(ExecutionTarget::Builtin(BuiltinAction::ChangeDirectory {
            target_path: path.to_string(),
        }))
    }
}

impl CommandSpec for ChangeDirSpec {
    fn command(&self) -> SupportedCommand {
        SupportedCommand::ChangeDirectory
    }

    fn description(&self) -> &'static str {
        "Changes the current terminal working directory to the target path."
    }

    fn capabilities(&self) -> CapabilitySet {
        CapabilitySet::from_iter([Capability::EnvironmentStateChange])
    }

    fn parameters(&self) -> &[ParameterSpec] {
        &self.parameters
    }

    fn builder(&self) -> Box<dyn CommandBuilder> {
        Box::new(ChangeDirBuilder)
    }

    fn examples(&self) -> &'static [&'static str] {
        &[
            "\"go to parent directory\" -> path = \"..\"",
            "\"switch to home folder\" -> path = \"~\"",
            "\"navigate into src directory\" -> path = \"src\"",
            "\"change directory to ~/Projects\" -> path = \"~/Projects\"",
        ]
    }
}
