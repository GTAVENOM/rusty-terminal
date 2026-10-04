use crate::ir::value::SemanticValue;
use crate::registry::capability::{Capability, CapabilitySet};
use crate::registry::command_enum::SupportedCommand;
use crate::registry::parameter::{ParameterSpec, ParameterType};
use crate::registry::spec::{BuildError, CommandBuilder, CommandSpec, ExecutionTarget};
use std::collections::HashMap;

pub struct ChmodSpec {
    parameters: Vec<ParameterSpec>,
}

impl ChmodSpec {
    pub fn new() -> Self {
        Self {
            parameters: vec![
                ParameterSpec::required(
                    "path",
                    ParameterType::Path,
                    "The file or directory path whose permissions should be changed.",
                ),
                ParameterSpec::required(
                    "mode",
                    ParameterType::String,
                    "The permission mode to apply (e.g. '+x' to make executable, '755', '644', 'u+w'). Example: 'make script.sh executable' -> mode = '+x'.",
                ),
                ParameterSpec::optional(
                    "recursive",
                    ParameterType::Boolean,
                    Some(SemanticValue::Boolean(false)),
                    "Whether to change permissions recursively (-R) for directories. Set recursive = true for folder recursion. Otherwise set recursive = false.",
                ),
            ],
        }
    }
}

pub struct ChmodBuilder;

impl CommandBuilder for ChmodBuilder {
    fn build_execution_target(
        &self,
        params: &HashMap<String, SemanticValue>,
    ) -> Result<ExecutionTarget, BuildError> {
        let path = params
            .get("path")
            .and_then(|v| v.as_str())
            .ok_or_else(|| BuildError::MissingParameter("path".to_string()))?;

        let mode = params
            .get("mode")
            .and_then(|v| v.as_str())
            .ok_or_else(|| BuildError::MissingParameter("mode".to_string()))?;

        let recursive = params
            .get("recursive")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        let mut argv = Vec::new();
        if recursive {
            argv.push("-R".to_string());
        }
        argv.push(mode.to_string());
        argv.push(path.to_string());

        Ok(ExecutionTarget::Process {
            executable: "chmod".to_string(),
            argv,
        })
    }
}

impl CommandSpec for ChmodSpec {
    fn command(&self) -> SupportedCommand {
        SupportedCommand::Chmod
    }

    fn description(&self) -> &'static str {
        "Changes file mode bits or permissions (such as making a script executable with +x or setting numeric modes like 755)."
    }

    fn capabilities(&self) -> CapabilitySet {
        CapabilitySet::from_iter([Capability::FileSystemWrite])
    }

    fn parameters(&self) -> &[ParameterSpec] {
        &self.parameters
    }

    fn builder(&self) -> Box<dyn CommandBuilder> {
        Box::new(ChmodBuilder)
    }

    fn examples(&self) -> &'static [&'static str] {
        &[
            "\"make install.sh executable\" -> path = \"install.sh\", mode = \"+x\"",
            "\"chmod +x run.sh\" -> path = \"run.sh\", mode = \"+x\"",
            "\"set permissions 644 on config.toml\" -> path = \"config.toml\", mode = \"644\"",
            "\"make all files in scripts executable recursively\" -> path = \"scripts\", mode = \"+x\", recursive = true",
        ]
    }
}
