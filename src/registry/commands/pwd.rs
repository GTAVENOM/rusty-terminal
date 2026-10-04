use crate::ir::value::SemanticValue;
use crate::registry::capability::{Capability, CapabilitySet};
use crate::registry::command_enum::SupportedCommand;
use crate::registry::parameter::ParameterSpec;
use crate::registry::spec::{BuildError, CommandBuilder, CommandSpec, ExecutionTarget};
use std::collections::HashMap;

pub struct PwdSpec {
    parameters: Vec<ParameterSpec>,
}

impl PwdSpec {
    pub fn new() -> Self {
        Self {
            parameters: Vec::new(),
        }
    }
}

pub struct PwdBuilder;

impl CommandBuilder for PwdBuilder {
    fn build_execution_target(
        &self,
        _params: &HashMap<String, SemanticValue>,
    ) -> Result<ExecutionTarget, BuildError> {
        Ok(ExecutionTarget::Process {
            executable: "pwd".to_string(),
            argv: Vec::new(),
        })
    }
}

impl CommandSpec for PwdSpec {
    fn command(&self) -> SupportedCommand {
        SupportedCommand::Pwd
    }

    fn description(&self) -> &'static str {
        "Prints the absolute pathname of the current working directory."
    }

    fn capabilities(&self) -> CapabilitySet {
        CapabilitySet::from_iter([Capability::FileSystemRead])
    }

    fn parameters(&self) -> &[ParameterSpec] {
        &self.parameters
    }

    fn builder(&self) -> Box<dyn CommandBuilder> {
        Box::new(PwdBuilder)
    }

    fn examples(&self) -> &'static [&'static str] {
        &[
            "\"where am I?\" -> pwd",
            "\"print working directory\" -> pwd",
            "\"show current directory path\" -> pwd",
            "\"pwd\" -> pwd",
        ]
    }
}
