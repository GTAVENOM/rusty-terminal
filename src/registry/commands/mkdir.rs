use crate::ir::value::SemanticValue;
use crate::registry::capability::{Capability, CapabilitySet};
use crate::registry::command_enum::SupportedCommand;
use crate::registry::parameter::{ParameterSpec, ParameterType};
use crate::registry::spec::{BuildError, CommandBuilder, CommandSpec, ExecutionTarget};
use std::collections::HashMap;

pub struct MkdirSpec {
    parameters: Vec<ParameterSpec>,
}

impl MkdirSpec {
    pub fn new() -> Self {
        Self {
            parameters: vec![
                ParameterSpec::required(
                    "path",
                    ParameterType::Path,
                    "The directory path or folder name to create. Preserves spaces in names intact. Example: 'hello world' creates folder 'hello world'.",
                ),
                ParameterSpec::optional(
                    "parents",
                    ParameterType::Boolean,
                    Some(SemanticValue::Boolean(false)),
                    "Whether to create intermediate parent directories as needed without error (mkdir -p). Set parents = true whenever creating nested paths, multi-level paths, or when the user mentions 'including directories in between', 'intermediate folders', 'nested', or 'parents'. Otherwise set parents = false. Example: 'make a/b/c including directories in between' -> parents = true.",
                ),
            ],
        }
    }
}

pub struct MkdirBuilder;

impl CommandBuilder for MkdirBuilder {
    fn build_execution_target(
        &self,
        params: &HashMap<String, SemanticValue>,
    ) -> Result<ExecutionTarget, BuildError> {
        let path = params
            .get("path")
            .and_then(|v| v.as_str())
            .ok_or_else(|| BuildError::MissingParameter("path".to_string()))?;

        let parents = params
            .get("parents")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        let mut argv = Vec::new();
        if parents {
            argv.push("-p".to_string());
        }
        argv.push(path.to_string());

        Ok(ExecutionTarget::Process {
            executable: "mkdir".to_string(),
            argv,
        })
    }
}

impl CommandSpec for MkdirSpec {
    fn command(&self) -> SupportedCommand {
        SupportedCommand::Mkdir
    }

    fn description(&self) -> &'static str {
        "Creates a new directory or folder on the filesystem at the specified path."
    }

    fn capabilities(&self) -> CapabilitySet {
        CapabilitySet::from_iter([Capability::FileSystemWrite])
    }

    fn parameters(&self) -> &[ParameterSpec] {
        &self.parameters
    }

    fn builder(&self) -> Box<dyn CommandBuilder> {
        Box::new(MkdirBuilder)
    }

    fn examples(&self) -> &'static [&'static str] {
        &[
            "\"make a folder named hello world\" -> path = \"hello world\", parents = false",
            "\"create a directory called \\\"hello && goodbye\\\" inside .\" -> path = \"./hello && goodbye\", parents = false",
            "\"create nested directories a/b/c\" -> path = \"a/b/c\", parents = true",
            "\"make ~/Projects/a/b/c exist including directories in between\" -> path = \"~/Projects/a/b/c\", parents = true",
        ]
    }
}
