use serde::{Deserialize, Serialize};

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct IndexStatus {
    pub chunks: u32,
    pub embedded_chunks: u32,
    pub updated_at: Option<String>,
    pub embedding_model: Option<String>,
    pub embedding_base_url: Option<String>,
    pub vectors_enabled: bool,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct MacroText {
    pub trigger: String,
    pub replace: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Chunk {
    pub source: String,
    pub heading: String,
    pub text: String,
    pub score: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchMode {
    Keywords,
    Vectors,
    Hybrid,
}

#[derive(Default, Clone, Debug)]
pub struct SearchOutcome {
    pub chunks: Vec<Chunk>,
    pub via: Vec<String>,
    pub vectors_used: bool,
}

#[derive(Clone, Debug)]
pub struct VectorState {
    pub index_exists: bool,
    pub status: IndexStatus,
    pub matches_settings: bool,
    pub can_embed: bool,
}
