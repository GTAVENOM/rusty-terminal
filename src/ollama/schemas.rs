use crate::commands::GenericCommand;
use serde_json::{json, Value};

/// Generates the fixed JSON Schema used in Ollama's `format` parameter
/// for translating natural language into bash commands.
pub fn command_json_schema() -> Value {
    let allowed_commands = GenericCommand::all_names();
    json!({
        "type": "object",
        "properties": {
            "base_command": {
                "type": "string",
                "enum": allowed_commands,
                "description": "The primary Unix utility to invoke (must be one of the allowed enum values)"
            },
            "command": {
                "type": "string",
                "description": "The exact and complete executable bash command line"
            },
            "explanation": {
                "type": "string",
                "description": "A concise explanation of what the command does and how its flags work"
            }
        },
        "required": ["base_command", "command", "explanation"]
    })
}
