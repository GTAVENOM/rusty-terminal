use crate::ir::value::SemanticValue;
use crate::ir::{ActionIR, CommandAction};
use crate::registry::SupportedCommand;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

use super::config::InferenceConfig;

#[derive(Debug, Serialize)]
pub struct ChatRequest {
    pub model: String,
    pub messages: Vec<ChatMessage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub options: Option<InferenceConfig>,
    pub stream: bool,
}

#[derive(Debug, Deserialize)]
pub struct ChatResponse {
    pub message: ChatMessage,
    #[allow(dead_code)]
    pub done: bool,
}

/// Raw payload returned by Ollama adhering to our action-specific schema.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActionResponseRaw {
    pub action: String,
    #[serde(default)]
    pub parameters: Option<HashMap<String, serde_json::Value>>,
    #[serde(default)]
    pub reason: Option<String>,
    #[serde(default)]
    pub question: Option<String>,
}

impl ActionResponseRaw {
    pub fn into_action_ir(self) -> Result<ActionIR, String> {
        match self.action.as_str() {
            "unsupported" => {
                let reason = self
                    .reason
                    .unwrap_or_else(|| "This capability is not supported by available actions.".to_string());
                Ok(ActionIR::Unsupported { reason })
            }
            "clarify" => {
                let question = self
                    .question
                    .unwrap_or_else(|| "Could you please clarify your request?".to_string());
                Ok(ActionIR::Clarify { question })
            }
            other => {
                let supported_cmd = SupportedCommand::from_str(other).ok_or_else(|| {
                    format!("Model returned unregistered action identifier '{}'", other)
                })?;

                let mut params = HashMap::new();
                if let Some(raw_params) = self.parameters {
                    for (k, v) in raw_params {
                        let sem_val = match v {
                            serde_json::Value::String(s) => SemanticValue::String(s),
                            serde_json::Value::Bool(b) => SemanticValue::Boolean(b),
                            serde_json::Value::Number(num) => {
                                if let Some(i) = num.as_i64() {
                                    SemanticValue::Integer(i)
                                } else {
                                    SemanticValue::String(num.to_string())
                                }
                            }
                            other_val => SemanticValue::String(other_val.to_string()),
                        };
                        params.insert(k, sem_val);
                    }
                }

                Ok(ActionIR::Execute(CommandAction::new(supported_cmd, params)))
            }
        }
    }
}
