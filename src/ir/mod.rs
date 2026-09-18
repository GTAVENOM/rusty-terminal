pub mod value;

pub use value::SemanticValue;

use crate::registry::command_enum::SupportedCommand;
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
pub enum ActionIR {
    Execute(CommandAction),
    Unsupported { reason: String },
    Clarify { question: String },
}

#[derive(Debug, Clone, PartialEq)]
pub struct CommandAction {
    pub command: SupportedCommand,
    pub parameters: HashMap<String, SemanticValue>,
}

impl CommandAction {
    pub fn new(command: SupportedCommand, parameters: HashMap<String, SemanticValue>) -> Self {
        Self { command, parameters }
    }
}
