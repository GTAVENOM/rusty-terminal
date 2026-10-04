use super::capability::CapabilitySet;
use super::command_enum::SupportedCommand;
use super::parameter::ParameterSpec;
use crate::ir::value::SemanticValue;
use std::collections::HashMap;
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum ExecutionTarget {
    Process {
        executable: String,
        argv: Vec<String>,
    },
    Builtin(BuiltinAction),
}

#[derive(Debug, Clone, PartialEq)]
pub enum BuiltinAction {
    ChangeDirectory {
        target_path: String,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub enum BuildError {
    MissingParameter(String),
    #[allow(dead_code)]
    InvalidValue { param: String, message: String },
}

impl fmt::Display for BuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingParameter(p) => write!(f, "Missing parameter '{}' during argument building", p),
            Self::InvalidValue { param, message } => {
                write!(f, "Invalid value for parameter '{}': {}", param, message)
            }
        }
    }
}

impl std::error::Error for BuildError {}

/// Translates validated semantic parameters into an ExecutionTarget (Process with argv or Builtin)
pub trait CommandBuilder: Send + Sync {
    fn build_execution_target(
        &self,
        params: &HashMap<String, SemanticValue>,
    ) -> Result<ExecutionTarget, BuildError>;
}

/// The declarative definition of a supported command capability.
pub trait CommandSpec: Send + Sync {
    fn command(&self) -> SupportedCommand;
    fn description(&self) -> &'static str;
    fn capabilities(&self) -> CapabilitySet;
    fn dynamic_capabilities(&self, _params: &HashMap<String, SemanticValue>) -> CapabilitySet {
        self.capabilities()
    }
    fn parameters(&self) -> &[ParameterSpec];
    fn builder(&self) -> Box<dyn CommandBuilder>;
    fn examples(&self) -> &'static [&'static str];
}
