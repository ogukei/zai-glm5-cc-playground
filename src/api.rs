use reqwest::Client;
use serde::{Deserialize, Serialize};

const API_URL: &str = "https://api.z.ai/api/anthropic/v1/messages";

#[derive(Serialize)]
pub struct MessagesRequest {
    pub model: String,
    pub max_tokens: u32,
    pub stream: bool,
    pub thinking: ThinkingConfig,
    pub messages: Vec<Message>,
}

#[derive(Serialize)]
pub struct ThinkingConfig {
    #[serde(rename = "type")]
    pub thinking_type: String,
    pub budget_tokens: u32,
}

#[derive(Serialize)]
pub struct Message {
    pub role: String,
    pub content: String,
}

#[derive(Deserialize, Debug)]
#[serde(tag = "type")]
pub enum SseEvent {
    #[serde(rename = "message_start")]
    MessageStart {
        #[allow(dead_code)]
        message: MessageInfo,
    },

    #[serde(rename = "content_block_start")]
    ContentBlockStart {
        #[allow(dead_code)]
        index: u32,
        content_block: ContentBlock,
    },

    #[serde(rename = "content_block_delta")]
    ContentBlockDelta {
        #[allow(dead_code)]
        index: u32,
        delta: Delta,
    },

    #[serde(rename = "content_block_stop")]
    ContentBlockStop {
        #[allow(dead_code)]
        index: u32,
    },

    #[serde(rename = "message_delta")]
    MessageDelta {
        #[allow(dead_code)]
        delta: MessageDeltaInfo,
    },

    #[serde(rename = "message_stop")]
    MessageStop,

    #[serde(rename = "ping")]
    Ping,

    #[serde(rename = "error")]
    Error { error: ApiError },
}

#[derive(Deserialize, Debug)]
pub struct MessageInfo {
    #[allow(dead_code)]
    pub id: Option<String>,
    #[allow(dead_code)]
    pub model: Option<String>,
}

#[derive(Deserialize, Debug)]
#[serde(tag = "type")]
pub enum ContentBlock {
    #[serde(rename = "thinking")]
    Thinking {
        #[allow(dead_code)]
        thinking: String,
    },

    #[serde(rename = "text")]
    Text {
        #[allow(dead_code)]
        text: String,
    },
}

#[derive(Deserialize, Debug)]
#[serde(tag = "type")]
pub enum Delta {
    #[serde(rename = "thinking_delta")]
    ThinkingDelta { thinking: String },

    #[serde(rename = "text_delta")]
    TextDelta { text: String },

    #[serde(rename = "signature_delta")]
    SignatureDelta {
        #[allow(dead_code)]
        signature: String,
    },
}

#[derive(Deserialize, Debug)]
pub struct MessageDeltaInfo {
    #[allow(dead_code)]
    pub stop_reason: Option<String>,
}

#[derive(Deserialize, Debug)]
pub struct ApiError {
    #[serde(rename = "type")]
    pub error_type: String,
    pub message: String,
}

pub fn build_request(
    client: &Client,
    api_key: &str,
    prompt: &str,
    budget_tokens: u32,
    max_tokens: u32,
) -> reqwest::RequestBuilder {
    let body = MessagesRequest {
        model: "glm-5".to_string(),
        max_tokens,
        stream: true,
        thinking: ThinkingConfig {
            thinking_type: "enabled".to_string(),
            budget_tokens,
        },
        messages: vec![Message {
            role: "user".to_string(),
            content: prompt.to_string(),
        }],
    };

    client
        .post(API_URL)
        .header("x-api-key", api_key)
        .header("anthropic-version", "2023-06-01")
        .json(&body)
}
