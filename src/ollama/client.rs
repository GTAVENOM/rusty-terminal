use super::models::{ChatMessage, ChatRequest, ChatResponse, CommandResponse};
use super::schemas::command_json_schema;
use anyhow::{Context, Result};
use std::env;

pub struct OllamaClient {
    base_url: String,
    model: String,
    client: reqwest::Client,
}

impl OllamaClient {
    pub fn new(base_url: String, model: String) -> Self {
        Self {
            base_url: base_url.trim_end_matches('/').to_string(),
            model,
            client: reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(120))
                .build()
                .unwrap_or_default(),
        }
    }

    /// Health check to ensure Ollama is accessible
    #[allow(dead_code)]
    pub async fn check_health(&self) -> Result<()> {
        let endpoint = format!("{}/api/tags", self.base_url);
        self.client
            .get(&endpoint)
            .send()
            .await
            .with_context(|| {
                format!(
                    "Unable to connect to Ollama at '{}'. Please make sure Ollama is running ('ollama serve').",
                    self.base_url
                )
            })?;
        Ok(())
    }

    /// Translates a natural language prompt into a structured command response adhering to the JSON schema.
    pub async fn translate_command(&self, prompt: &str) -> Result<CommandResponse> {
        let os = env::consts::OS;
        let system_prompt = format!(
            "You are a specialized Unix/Bash command generator running on {os}. \
            Translate the user's natural language request into an exact bash command. \
            Pick the base_command strictly from the allowed enum. \
            The 'command' field MUST be the complete executable command line starting with the base_command \
            (e.g., 'mkdir my_folder' or 'find . -name \"*.py\"'). Never omit the base_command from 'command'. \
            Provide a clear and concise explanation of what the command does and how its flags work.",
        );

        let request = ChatRequest {
            model: self.model.clone(),
            messages: vec![
                ChatMessage {
                    role: "system".to_string(),
                    content: system_prompt,
                },
                ChatMessage {
                    role: "user".to_string(),
                    content: prompt.to_string(),
                },
            ],
            format: Some(command_json_schema()),
            stream: false,
        };

        let endpoint = format!("{}/api/chat", self.base_url);
        let res = self
            .client
            .post(&endpoint)
            .json(&request)
            .send()
            .await
            .with_context(|| format!("Failed to send request to Ollama endpoint '{}'", endpoint))?;

        if !res.status().is_success() {
            let error_text = res.text().await.unwrap_or_default();
            anyhow::bail!("Ollama error ({}): {}", self.model, error_text);
        }

        let chat_res: ChatResponse = res
            .json()
            .await
            .context("Failed to parse Ollama chat response")?;

        let parsed: CommandResponse = serde_json::from_str(&chat_res.message.content).with_context(|| {
            format!(
                "Failed to deserialize model response into CommandResponse schema. Raw content: {}",
                chat_res.message.content
            )
        })?;

        Ok(parsed)
    }

    /// Freeform question mode - answers terminal and bash questions in plain text.
    /// If `detailed` is false, asks for a very brief answer for speed.
    /// If `detailed` is true, asks for a comprehensive explanation with syntax, flags, and examples.
    pub async fn ask_question(&self, query: &str, detailed: bool) -> Result<String> {
        let os = env::consts::OS;
        let system_prompt = if detailed {
            format!(
                "You are an expert terminal and bash assistant running on {os}. \
                Provide a detailed and thorough explanation of the user's question. \
                Include syntax, options/flags, concrete practical examples, edge cases, and best practices."
            )
        } else {
            format!(
                "You are a concise terminal and bash assistant running on {os}. \
                Answer the user's question VERY BRIEFLY in 1 to 3 sentences or a quick code snippet. \
                Be direct, quick, and informative without unnecessary preamble."
            )
        };

        let request = ChatRequest {
            model: self.model.clone(),
            messages: vec![
                ChatMessage {
                    role: "system".to_string(),
                    content: system_prompt,
                },
                ChatMessage {
                    role: "user".to_string(),
                    content: query.to_string(),
                },
            ],
            format: None,
            stream: false,
        };

        let endpoint = format!("{}/api/chat", self.base_url);
        let res = self
            .client
            .post(&endpoint)
            .json(&request)
            .send()
            .await
            .with_context(|| format!("Failed to send request to Ollama endpoint '{}'", endpoint))?;

        if !res.status().is_success() {
            let error_text = res.text().await.unwrap_or_default();
            anyhow::bail!("Ollama error ({}): {}", self.model, error_text);
        }

        let chat_res: ChatResponse = res
            .json()
            .await
            .context("Failed to parse Ollama chat response")?;

        Ok(chat_res.message.content.trim().to_string())
    }
}
