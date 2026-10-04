use crate::ir::value::SemanticValue;
use crate::registry::capability::{Capability, CapabilitySet};
use crate::registry::command_enum::SupportedCommand;
use crate::registry::parameter::{ParameterSpec, ParameterType};
use crate::registry::spec::{BuildError, CommandBuilder, CommandSpec, ExecutionTarget};
use std::collections::HashMap;

pub struct CopySpec {
    parameters: Vec<ParameterSpec>,
}

impl CopySpec {
    pub fn new() -> Self {
        Self {
            parameters: vec![
                ParameterSpec::required(
                    "source",
                    ParameterType::Path,
                    "The source file or directory path to copy.",
                ),
                ParameterSpec::required(
                    "destination",
                    ParameterType::Path,
                    "The destination directory or new file path.",
                ),
                ParameterSpec::optional(
                    "recursive",
                    ParameterType::Boolean,
                    Some(SemanticValue::Boolean(false)),
                    "Whether to copy directories and their contents recursively (cp -r). Set recursive = true when copying a directory or folder. Set recursive = false when copying a single file.",
                ),
            ],
        }
    }
}

pub struct CopyBuilder;

impl CommandBuilder for CopyBuilder {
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

        let recursive = params
            .get("recursive")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        let mut argv = Vec::new();
        if recursive {
            argv.push("-R".to_string());
        }
        argv.push(source.to_string());
        argv.push(destination.to_string());

        Ok(ExecutionTarget::Process {
            executable: "cp".to_string(),
            argv,
        })
    }
}

impl CommandSpec for CopySpec {
    fn command(&self) -> SupportedCommand {
        SupportedCommand::Copy
    }

    fn description(&self) -> &'static str {
        "Copies files or directories from a source location to a destination path."
    }

    fn capabilities(&self) -> CapabilitySet {
        CapabilitySet::from_iter([Capability::FileSystemWrite])
    }

    fn parameters(&self) -> &[ParameterSpec] {
        &self.parameters
    }

    fn builder(&self) -> Box<dyn CommandBuilder> {
        Box::new(CopyBuilder)
    }

    fn examples(&self) -> &'static [&'static str] {
        &[
            "\"copy file.txt to backup.txt\" -> source = \"file.txt\", destination = \"backup.txt\", recursive = false",
            "\"copy folder src to backup\" -> source = \"src\", destination = \"backup\", recursive = true",
        ]
    }
}
