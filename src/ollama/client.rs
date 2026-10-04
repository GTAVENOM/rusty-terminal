use super::config::InferenceConfig;
use super::models::{ActionResponseRaw, ChatMessage, ChatRequest, ChatResponse};
use crate::ir::ActionIR;
use crate::registry::CommandRegistry;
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
                .timeout(std::time::Duration::from_secs(300))
                .build()
                .unwrap_or_default(),
        }
    }

    /// Translates a natural language prompt into an ActionIR representation
    /// using the dynamic JSON Schema derived from the CommandRegistry and
    /// explicit deterministic inference options.
    /// Returns both the parsed ActionIR and the raw JSON string from Ollama.
    pub async fn parse_action(
        &self,
        prompt: &str,
        registry: &CommandRegistry,
        config: &InferenceConfig,
    ) -> Result<(ActionIR, String)> {
        let os = env::consts::OS;
        let system_prompt = registry.generate_system_prompt(os);
        let schema = registry.generate_json_schema();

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
            format: Some(schema),
            options: Some(config.clone()),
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

        let raw_content = chat_res.message.content.clone();
        let raw: ActionResponseRaw = serde_json::from_str(&raw_content).with_context(|| {
            format!(
                "Failed to deserialize model response into ActionResponseRaw. Raw content: {}",
                raw_content
            )
        })?;

        let action_ir = raw
            .into_action_ir()
            .map_err(|e| anyhow::anyhow!("Action mapping error: {}", e))?;

        Ok((action_ir, raw_content))
    }

    /// Freeform question mode - answers terminal and bash questions in plain text.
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
            options: Some(InferenceConfig::creative()),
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
