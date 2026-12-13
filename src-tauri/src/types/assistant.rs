use serde::{Deserialize, Serialize};

#[derive(Deserialize, Clone, Debug)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum AssistantEvent {
    Delta { text: String },
    Sources { sources: Vec<String> },
    Done,
    Error { message: String },
}

#[derive(Debug, PartialEq, Eq)]
pub enum SseItem {
    Data(String),
    Done,
}
