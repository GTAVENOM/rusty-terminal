use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Serialize)]
pub struct ChatRequest {
    pub model: String,
    pub messages: Vec<ChatMessage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format: Option<serde_json::Value>,
    pub stream: bool,
}

#[derive(Debug, Deserialize)]
pub struct ChatResponse {
    pub message: ChatMessage,
    #[allow(dead_code)]
    pub done: bool,
}

/// The structured payload returned by Ollama adhering to our JSON schema.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandResponse {
    pub base_command: String,
    pub command: String,
    pub explanation: String,
}
