use serde::{Deserialize, Serialize};

/// Centralized inference parameters sent to Ollama's `options` field.
/// Controls sampling behavior and ensures deterministic outputs.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InferenceConfig {
    /// Controls randomness. 0.0 means completely deterministic (greedy sampling).
    pub temperature: f32,

    /// Nucleus sampling probability threshold (optional).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top_p: Option<f32>,

    /// Top-k tokens to sample from (optional).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top_k: Option<u32>,

    /// Maximum number of tokens to predict (optional).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub num_predict: Option<i32>,
}

impl Default for InferenceConfig {
    fn default() -> Self {
        Self::deterministic()
    }
}

impl InferenceConfig {
    /// Deterministic inference preset (temperature = 0.0) for command translation.
    pub fn deterministic() -> Self {
        Self {
            temperature: 0.0,
            top_p: None,
            top_k: None,
            num_predict: None,
        }
    }

    /// Creative preset (temperature = 0.7) for conversational explanations in question mode.
    pub fn creative() -> Self {
        Self {
            temperature: 0.7,
            top_p: None,
            top_k: None,
            num_predict: None,
        }
    }

    /// Custom temperature configuration.
    pub fn with_temperature(temperature: f32) -> Self {
        Self {
            temperature,
            top_p: None,
            top_k: None,
            num_predict: None,
        }
    }
}
