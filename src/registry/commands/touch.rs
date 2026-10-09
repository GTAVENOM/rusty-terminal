use crate::ir::value::SemanticValue;
use crate::registry::capability::{Capability, CapabilitySet};
use crate::registry::command_enum::SupportedCommand;
use crate::registry::parameter::{ParameterSpec, ParameterType};
use crate::registry::spec::{BuildError, CommandBuilder, CommandSpec, ExecutionTarget};
use std::collections::HashMap;

pub struct TouchSpec {
    parameters: Vec<ParameterSpec>,
}

impl TouchSpec {
    pub fn new() -> Self {
        Self {
            parameters: vec![
                ParameterSpec::required(
                    "path",
                    ParameterType::Path,
                    "The file path to create or touch (e.g. 'notes.txt', 'script.sh'). You MUST set this to the filename specified in the request. NEVER set path to '.' for touch.",
                ),
            ],
        }
    }
}

pub struct TouchBuilder;

impl CommandBuilder for TouchBuilder {
    fn build_execution_target(
        &self,
        params: &HashMap<String, SemanticValue>,
    ) -> Result<ExecutionTarget, BuildError> {
        let path = params
            .get("path")
            .and_then(|v| v.as_str())
            .ok_or_else(|| BuildError::MissingParameter("path".to_string()))?;

        Ok(ExecutionTarget::Process {
            executable: "touch".to_string(),
            argv: vec![path.to_string()],
        })
    }
}

impl CommandSpec for TouchSpec {
    fn command(&self) -> SupportedCommand {
        SupportedCommand::Touch
    }

    fn description(&self) -> &'static str {
        "Creates an empty file or updates the access and modification times of an existing file."
    }

    fn capabilities(&self) -> CapabilitySet {
        CapabilitySet::from_iter([Capability::FileSystemWrite])
    }

    fn parameters(&self) -> &[ParameterSpec] {
        &self.parameters
    }

    fn builder(&self) -> Box<dyn CommandBuilder> {
        Box::new(TouchBuilder)
    }

    fn examples(&self) -> &'static [&'static str] {
        &[
            "\"touch test.txt\" -> path = \"test.txt\"",
            "\"create an empty file called notes.txt\" -> path = \"notes.txt\"",
            "\"create empty file notes.md\" -> path = \"notes.md\"",
            "\"make a new file called script.sh\" -> path = \"script.sh\"",
        ]
    }
}
