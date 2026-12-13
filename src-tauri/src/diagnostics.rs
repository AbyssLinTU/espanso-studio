use crate::assistant::{self, ChatMessage, SseItem, SseParser};
use crate::index::{self, SearchMode, SearchOutcome};
use crate::settings::{self, allows_empty_key, ProviderConfig};
use crate::embeddings;
use futures_util::StreamExt;
use serde::Serialize;
use std::collections::VecDeque;
use std::future::Future;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, State};

const MAX_TRACES: usize = 50;
const MAX_ANSWER_CHARS: usize = 4000;
const MAX_DETAIL_CHARS: usize = 600;
const AGENT_TIMEOUT: Duration = Duration::from_secs(30);
const EMBED_TIMEOUT: Duration = Duration::from_secs(20);
const MAX_ERROR_BODY: usize = 64 * 1024;
const MAX_SSE_BUFFER: usize = 1024 * 1024;
const PROBE_QUESTION: &str = "Reply with the single word: pong";
const PROBE_SYSTEM: &str = "You are a connectivity test. Follow the user's instruction exactly.";
const EMBED_PROBE: &str = "espanso trigger test";
const SEARCH_QUERY: &str = "how do I create a trigger with a date variable";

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

#[derive(Default)]
struct TraceInner {
    next_id: u64,
    items: VecDeque<Trace>,
}

#[derive(Default)]
pub struct TraceStore {
    inner: Mutex<TraceInner>,
}

impl TraceStore {
    pub fn push(&self, mut trace: Trace) -> u64 {
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        g.next_id += 1;
        trace.id = g.next_id;
        if g.items.len() >= MAX_TRACES {
            g.items.pop_front();
        }
        g.items.push_back(trace);
        g.next_id
    }

    pub fn list(&self) -> Vec<Trace> {
        let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        g.items.iter().rev().cloned().collect()
    }

    pub fn clear(&self) {
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        g.items.clear();
    }
}

pub struct TraceDraft {
    started_at: u64,
    started: Instant,
    pub question: String,
    pub model: String,
    vectors_used: bool,
    hits: Vec<TraceHit>,
    first_token_ms: Option<u64>,
    output_chars: u32,
    answer: String,
    answer_chars: usize,
}

impl TraceDraft {
    pub fn new() -> Self {
        TraceDraft {
            started_at: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_millis() as u64)
                .unwrap_or(0),
            started: Instant::now(),
            question: String::new(),
            model: String::new(),
            vectors_used: false,
            hits: Vec::new(),
            first_token_ms: None,
            output_chars: 0,
            answer: String::new(),
            answer_chars: 0,
        }
    }

    pub fn set_hits(&mut self, outcome: &SearchOutcome) {
        self.vectors_used = outcome.vectors_used;
        self.hits = outcome
            .chunks
            .iter()
            .zip(outcome.via.iter())
            .map(|(c, via)| TraceHit {
                source: c.source.clone(),
                heading: c.heading.clone(),
                score: c.score,
                via: via.clone(),
            })
            .collect();
    }

    pub fn on_delta(&mut self, text: &str) {
        if self.first_token_ms.is_none() {
            self.first_token_ms = Some(self.started.elapsed().as_millis() as u64);
        }
        let count = text.chars().count();
        self.output_chars = self.output_chars.saturating_add(count as u32);
        if self.answer_chars < MAX_ANSWER_CHARS {
            let room = MAX_ANSWER_CHARS - self.answer_chars;
            let piece: String = text.chars().take(room).collect();
            self.answer_chars += piece.chars().count();
            self.answer.push_str(&piece);
        }
    }

    pub fn finish(self, status: &str, error: Option<String>) -> Trace {
        Trace {
            id: 0,
            started_at: self.started_at,
            question: self.question,
            model: self.model,
            vectors_used: self.vectors_used,
            hits: self.hits,
            first_token_ms: self.first_token_ms,
            total_ms: self.started.elapsed().as_millis() as u64,
            output_chars: self.output_chars,
            answer: self.answer,
            status: status.to_string(),
            error,
        }
    }
}

fn redact_all(text: String, keys: &[&str]) -> String {
    let mut out = text;
    for k in keys {
        out = settings::redact(out, k);
    }
    if out.chars().count() > MAX_DETAIL_CHARS {
        let cut: String = out.chars().take(MAX_DETAIL_CHARS).collect();
        format!("{}...", cut)
    } else {
        out
    }
}

fn host_of(url: &str) -> String {
    reqwest::Url::parse(url.trim())
        .ok()
        .and_then(|u| u.host_str().map(|h| h.to_string()))
        .unwrap_or_else(|| "invalid url".to_string())
}

fn yes_no(v: bool) -> &'static str {
    if v {
        "yes"
    } else {
        "no"
    }
}

fn settings_detail(label: &str, cfg: &ProviderConfig, key_present: bool) -> (bool, String) {
    let mut problems: Vec<String> = Vec::new();
    if cfg.model.trim().is_empty() {
        problems.push("model is empty".into());
    }
    if let Err(e) = settings::validate_base_url(&cfg.base_url) {
        problems.push(e);
    }
    if !key_present && !allows_empty_key(&cfg.preset) {
        problems.push(format!("{} API key is not set", label));
    }
    let mut detail = format!(
        "preset: {}, model: {}, base url host: {}, key present: {}",
        cfg.preset,
        cfg.model.trim(),
        host_of(&cfg.base_url),
        yes_no(key_present)
    );
    if !problems.is_empty() {
        detail.push_str(&format!("\nProblems: {}", problems.join("; ")));
    }
    (problems.is_empty(), detail)
}

fn hit_lines(outcome: &SearchOutcome, limit: usize) -> Vec<String> {
    outcome
        .chunks
        .iter()
        .take(limit)
        .map(|c| format!("{} > {} ({:.4})", c.source, c.heading, c.score))
        .collect()
}

#[derive(Default)]
struct ProbeState {
    text: String,
    first_token: Option<Duration>,
    finished: bool,
}

impl ProbeState {
    fn consume(&mut self, item: SseItem, start: Instant) -> Result<(), String> {
        match item {
            SseItem::Done => self.finished = true,
            SseItem::Data(data) => {
                if let Some(msg) = assistant::extract_stream_error(&data) {
                    return Err(format!("The provider reported an error: {}", msg));
                }
                if let Some(t) = assistant::extract_delta(&data) {
                    if self.first_token.is_none() {
                        self.first_token = Some(start.elapsed());
                    }
                    self.text.push_str(&t);
                }
                if assistant::has_finish_reason(&data) {
                    self.finished = true;
                }
            }
        }
        Ok(())
    }
}

fn describe_probe(st: &ProbeState, total: Duration) -> Result<String, String> {
    if !st.finished {
        return Err(format!("The response was cut off after {} ms", total.as_millis()));
    }
    let reply: String = st.text.split_whitespace().collect::<Vec<_>>().join(" ");
    if reply.is_empty() {
        return Err("The provider returned an empty reply".into());
    }
    let reply: String = reply.chars().take(200).collect();
    let first = st.first_token.map(|d| d.as_millis()).unwrap_or(0);
    Ok(format!(
        "time to first token: {} ms, total: {} ms, reply: {}",
        first,
        total.as_millis(),
        reply
    ))
}

async fn agent_probe(cfg: &ProviderConfig, key: Option<&str>) -> Result<String, String> {
    if key.is_none() && !allows_empty_key(&cfg.preset) {
        return Err("No API key is set for the agent".into());
    }
    if cfg.model.trim().is_empty() {
        return Err("Model is empty".into());
    }
    let base = settings::validate_base_url(&cfg.base_url)?;
    let history = [ChatMessage {
        role: "user".into(),
        content: PROBE_QUESTION.into(),
    }];
    let body = assistant::build_request_body(cfg.model.trim(), PROBE_SYSTEM, &history);
    let url = format!("{}/chat/completions", base);
    let start = Instant::now();
    let work = async {
        let client = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(15))
            .build()
            .map_err(|e| e.to_string())?;
        let mut req = client.post(&url).header("Accept", "text/event-stream").json(&body);
        if let Some(k) = key {
            req = req.bearer_auth(k);
        }
        let resp = req
            .send()
            .await
            .map_err(|e| format!("Could not reach the provider: {}", e.without_url()))?;
        let status = resp.status();
        if !status.is_success() {
            let text = settings::read_limited(resp, MAX_ERROR_BODY, true).await.unwrap_or_default();
            return Err(assistant::error_message_from_body(status.as_u16(), &text));
        }
        let mut parser = SseParser::new();
        let mut stream = Box::pin(resp.bytes_stream());
        let mut st = ProbeState::default();
        while !st.finished {
            let Some(chunk) = stream.next().await else {
                break;
            };
            let bytes = chunk.map_err(|e| format!("The stream was interrupted: {}", e.without_url()))?;
            for item in parser.push(&bytes) {
                st.consume(item, start)?;
                if st.finished {
                    break;
                }
            }
            if parser.buffered() > MAX_SSE_BUFFER {
                return Err("The provider sent an oversized event".into());
            }
        }
        if !st.finished {
            for item in parser.finish() {
                st.consume(item, start)?;
            }
        }
        Ok::<_, String>(st)
    };
    let st = tokio::time::timeout(AGENT_TIMEOUT, work)
        .await
        .map_err(|_| "No complete reply within 30 seconds".to_string())??;
    describe_probe(&st, start.elapsed())
}

async fn timed<F>(name: &str, fut: F) -> DiagnosticStep
where
    F: Future<Output = (bool, String)>,
{
    let start = Instant::now();
    let (ok, detail) = fut.await;
    DiagnosticStep {
        name: name.to_string(),
        ok,
        detail,
        ms: start.elapsed().as_millis() as u64,
    }
}

fn result_pair(r: Result<String, String>, keys: &[&str]) -> (bool, String) {
    match r {
        Ok(d) => (true, redact_all(d, keys)),
        Err(e) => (false, redact_all(e, keys)),
    }
}

async fn search_step(app: &AppHandle, mode: SearchMode, keys: &[&str]) -> (bool, String) {
    match index::search_with_mode(app, SEARCH_QUERY, 3, mode).await {
        Ok(outcome) => {
            let mut lines = hit_lines(&outcome, 3);
            if lines.is_empty() {
                return (false, "No hits. Rebuild the index if it is empty.".to_string());
            }
            if mode == SearchMode::Hybrid && !outcome.vectors_used {
                lines.push("(keywords only, vectors were not used)".to_string());
            }
            (true, redact_all(lines.join("\n"), keys))
        }
        Err(e) => (false, redact_all(e, keys)),
    }
}

fn index_detail(state: &index::VectorState, cfg: &settings::Settings) -> (bool, String) {
    let st = &state.status;
    let mut lines = vec![format!(
        "chunks: {}, embedded: {}, index model: {}",
        st.chunks,
        st.embedded_chunks,
        st.embedding_model.as_deref().unwrap_or("none")
    )];
    let mut ok = st.chunks > 0;
    if !state.index_exists {
        lines.push("The index has not been built yet. Rebuild it in Settings.".into());
        ok = false;
    } else if st.chunks == 0 {
        lines.push("The index is empty. Rebuild it in Settings.".into());
    }
    if st.vectors_enabled && !state.matches_settings {
        lines.push(format!(
            "Mismatch: index vectors were built with {} at {}, current settings use {} at {}. Rebuild the index.",
            st.embedding_model.as_deref().unwrap_or("none"),
            st.embedding_base_url.as_deref().map(host_of).unwrap_or_else(|| "none".into()),
            cfg.embeddings.model.trim(),
            host_of(&cfg.embeddings.base_url)
        ));
        ok = false;
    } else if st.vectors_enabled && st.embedded_chunks < st.chunks {
        lines.push(format!("{} chunks have no vectors. Rebuild the index.", st.chunks - st.embedded_chunks));
        ok = false;
    } else if !st.vectors_enabled && state.can_embed && state.index_exists {
        lines.push("Embeddings are configured but the index has no vectors. Rebuild the index.".into());
        ok = false;
    } else if !state.can_embed {
        lines.push("Embeddings are not configured, keyword search only.".into());
    }
    (ok, lines.join("\n"))
}

#[tauri::command]
pub async fn run_diagnostics(app: AppHandle) -> Result<DiagnosticsReport, String> {
    let cfg = settings::load_settings(&app);
    let agent_key = settings::api_key_async("agent").await;
    let embed_key = settings::api_key_async("embeddings").await;
    let agent_key_err = agent_key.as_ref().err().cloned();
    let embed_key_err = embed_key.as_ref().err().cloned();
    let agent_key = agent_key.unwrap_or(None);
    let embed_key = embed_key.unwrap_or(None);
    let ak = agent_key.clone().unwrap_or_default();
    let ek = embed_key.clone().unwrap_or_default();
    let keys: Vec<&str> = vec![ak.as_str(), ek.as_str()];
    let mut steps = Vec::new();

    steps.push(
        timed("Agent settings", async {
            let (ok, mut detail) = settings_detail("Agent", &cfg.agent, agent_key.is_some());
            if let Some(e) = &agent_key_err {
                detail.push_str(&format!("\nKey store error: {}", e));
                return (false, redact_all(detail, &keys));
            }
            (ok, redact_all(detail, &keys))
        })
        .await,
    );

    steps.push(
        timed("Agent streaming reply", async {
            result_pair(agent_probe(&cfg.agent, agent_key.as_deref()).await, &keys)
        })
        .await,
    );

    let embed_configured = embed_key.is_some() || allows_empty_key(&cfg.embeddings.preset);

    steps.push(
        timed("Embeddings settings", async {
            let (ok, mut detail) = settings_detail("Embeddings", &cfg.embeddings, embed_key.is_some());
            if let Some(e) = &embed_key_err {
                detail.push_str(&format!("\nKey store error: {}", e));
                return (false, redact_all(detail, &keys));
            }
            if !embed_configured {
                return (true, redact_all(format!("{}\nnot configured, keyword search only", detail), &keys));
            }
            (ok, redact_all(detail, &keys))
        })
        .await,
    );

    steps.push(
        timed("Embedding call", async {
            if !embed_configured {
                return (true, "not configured, keyword search only".to_string());
            }
            let start = Instant::now();
            let r = embeddings::embed_all(
                &cfg.embeddings.base_url,
                &cfg.embeddings.model,
                embed_key.as_deref(),
                &[EMBED_PROBE.to_string()],
                EMBED_TIMEOUT,
            )
            .await
            .and_then(|mut v| {
                v.pop()
                    .map(|e| format!("vector dimension: {}, {} ms", e.len(), start.elapsed().as_millis()))
                    .ok_or_else(|| "The provider returned no vector".to_string())
            });
            result_pair(r, &keys)
        })
        .await,
    );

    let state = index::vector_state(&app).await;
    steps.push(
        timed("Index status", async {
            match &state {
                Ok(s) => {
                    let (ok, d) = index_detail(s, &cfg);
                    (ok, redact_all(d, &keys))
                }
                Err(e) => (false, redact_all(e.clone(), &keys)),
            }
        })
        .await,
    );

    steps.push(timed("Search: keywords", search_step(&app, SearchMode::Keywords, &keys)).await);

    let vectors_skip = match &state {
        Ok(s) => s.unusable_reason().map(|r| r.to_string()),
        Err(e) => Some(format!("index unavailable: {}", e)),
    };
    steps.push(
        timed("Search: vectors", async {
            match &vectors_skip {
                Some(reason) => (true, redact_all(format!("skipped: {}", reason), &keys)),
                None => search_step(&app, SearchMode::Vectors, &keys).await,
            }
        })
        .await,
    );

    steps.push(timed("Search: hybrid", search_step(&app, SearchMode::Hybrid, &keys)).await);

    Ok(DiagnosticsReport { steps })
}

#[tauri::command]
pub fn assistant_traces(store: State<'_, TraceStore>) -> Vec<Trace> {
    store.list()
}

#[tauri::command]
pub fn clear_assistant_traces(store: State<'_, TraceStore>) {
    store.clear();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::Chunk;

    fn sample(question: &str) -> Trace {
        let mut d = TraceDraft::new();
        d.question = question.into();
        d.finish("ok", None)
    }

    #[test]
    fn store_keeps_last_fifty_newest_first() {
        let s = TraceStore::default();
        for i in 0..60 {
            s.push(sample(&format!("q{}", i)));
        }
        let list = s.list();
        assert_eq!(list.len(), 50);
        assert_eq!(list[0].question, "q59");
        assert_eq!(list[49].question, "q10");
        assert!(list[0].id > list[1].id);
        s.clear();
        assert!(s.list().is_empty());
        let id = s.push(sample("again"));
        assert_eq!(id, 61);
    }

    #[test]
    fn draft_records_first_token_and_truncates_answer() {
        let mut d = TraceDraft::new();
        d.on_delta(&"a".repeat(3000));
        d.on_delta(&"\u{43f}".repeat(2000));
        let t = d.finish("ok", None);
        assert_eq!(t.output_chars, 5000);
        assert_eq!(t.answer.chars().count(), MAX_ANSWER_CHARS);
        assert!(t.first_token_ms.is_some());
    }

    #[test]
    fn draft_without_tokens_has_no_first_token() {
        let t = TraceDraft::new().finish("error", Some("boom".into()));
        assert!(t.first_token_ms.is_none());
        assert_eq!(t.status, "error");
        assert_eq!(t.error.as_deref(), Some("boom"));
    }

    #[test]
    fn draft_copies_hits_with_via() {
        let outcome = SearchOutcome {
            chunks: vec![Chunk {
                source: "a.md".into(),
                heading: "H".into(),
                text: "body".into(),
                score: 0.5,
            }],
            via: vec!["both".into()],
            vectors_used: true,
        };
        let mut d = TraceDraft::new();
        d.set_hits(&outcome);
        let t = d.finish("ok", None);
        assert!(t.vectors_used);
        assert_eq!(t.hits[0].via, "both");
        assert_eq!(t.hits[0].source, "a.md");
    }

    #[test]
    fn trace_serializes_camel_case_without_text_of_chunks() {
        let v = serde_json::to_value(sample("q")).unwrap();
        for k in ["startedAt", "vectorsUsed", "firstTokenMs", "totalMs", "outputChars"] {
            assert!(v.get(k).is_some(), "missing {}", k);
        }
    }

    #[test]
    fn redaction_hides_keys_and_limits_length() {
        let r = redact_all("bad sk-secret and sk-other".into(), &["sk-secret", "", "sk-other"]);
        assert!(!r.contains("sk-secret") && !r.contains("sk-other"));
        let long = redact_all("x".repeat(2000), &[]);
        assert!(long.chars().count() <= MAX_DETAIL_CHARS + 3);
    }

    #[test]
    fn settings_detail_reports_presence_not_value() {
        let cfg = ProviderConfig::default();
        let (ok, d) = settings_detail("Agent", &cfg, true);
        assert!(ok);
        assert!(d.contains("api.openai.com"));
        assert!(d.contains("key present: yes"));
        let (ok, d) = settings_detail("Agent", &cfg, false);
        assert!(!ok);
        assert!(d.contains("key present: no"));
        assert!(d.contains("API key is not set"));
    }

    #[test]
    fn probe_state_measures_stream() {
        let start = Instant::now();
        let mut st = ProbeState::default();
        st.consume(SseItem::Data(r#"{"choices":[{"delta":{"content":"po"}}]}"#.into()), start).unwrap();
        st.consume(SseItem::Data(r#"{"choices":[{"delta":{"content":"ng"}}]}"#.into()), start).unwrap();
        assert!(describe_probe(&st, Duration::from_millis(5)).is_err());
        st.consume(SseItem::Done, start).unwrap();
        let d = describe_probe(&st, Duration::from_millis(5)).unwrap();
        assert!(d.contains("reply: pong"));
        assert!(d.contains("total: 5 ms"));
    }

    #[test]
    fn probe_state_surfaces_errors_and_empty_replies() {
        let start = Instant::now();
        let mut st = ProbeState::default();
        let e = st
            .consume(SseItem::Data(r#"{"error":{"message":"quota"}}"#.into()), start)
            .unwrap_err();
        assert!(e.contains("quota"));
        st.consume(SseItem::Done, start).unwrap();
        assert!(describe_probe(&st, Duration::from_millis(1)).unwrap_err().contains("empty"));
    }

    #[test]
    fn hit_lines_use_source_heading_score_format() {
        let outcome = SearchOutcome {
            chunks: vec![Chunk {
                source: "a.md".into(),
                heading: "Dates".into(),
                text: String::new(),
                score: 0.016393,
            }],
            via: vec!["keyword".into()],
            vectors_used: false,
        };
        assert_eq!(hit_lines(&outcome, 3), vec!["a.md > Dates (0.0164)".to_string()]);
    }

    #[test]
    fn index_detail_flags_mismatch_and_missing_vectors() {
        let cfg = settings::Settings::default();
        let mut status = crate::index::IndexStatus {
            chunks: 10,
            embedded_chunks: 10,
            updated_at: None,
            embedding_model: Some("old-model".into()),
            embedding_base_url: Some("https://api.openai.com/v1".into()),
            vectors_enabled: true,
        };
        let state = index::VectorState {
            index_exists: true,
            status: status.clone(),
            matches_settings: false,
            can_embed: true,
        };
        let (ok, d) = index_detail(&state, &cfg);
        assert!(!ok);
        assert!(d.contains("Mismatch"));
        status.embedding_model = Some(cfg.embeddings.model.clone());
        let state = index::VectorState {
            index_exists: true,
            status: status.clone(),
            matches_settings: true,
            can_embed: true,
        };
        assert!(index_detail(&state, &cfg).0);
        status.vectors_enabled = false;
        status.embedded_chunks = 0;
        let state = index::VectorState {
            index_exists: true,
            status,
            matches_settings: false,
            can_embed: false,
        };
        let (ok, d) = index_detail(&state, &cfg);
        assert!(ok);
        assert!(d.contains("keyword search only"));
    }
}
