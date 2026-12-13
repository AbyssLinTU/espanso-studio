use serde::Serialize;

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticStep {
    pub name: String,
    pub ok: bool,
    pub detail: String,
    pub ms: u64,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticsReport {
    pub steps: Vec<DiagnosticStep>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct TraceHit {
    pub source: String,
    pub heading: String,
    pub score: f64,
    pub via: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Trace {
    pub id: u64,
    pub started_at: u64,
    pub question: String,
    pub model: String,
    pub vectors_used: bool,
    pub hits: Vec<TraceHit>,
    pub first_token_ms: Option<u64>,
    pub total_ms: u64,
    pub output_chars: u32,
    pub answer: String,
    pub status: String,
    pub error: Option<String>,
}
