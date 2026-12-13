use futures_util::StreamExt;
use serde_json::{json, Value};
use std::sync::Mutex;
use std::time::Duration;
use tauri::ipc::Channel;
use tauri::{AppHandle, State};
use tokio::sync::watch;

use crate::diagnostics::{TraceDraft, TraceStore};
use crate::prompt;

mod sse;

pub use crate::types::assistant::*;
pub use sse::*;
use crate::{index, settings};

const IDLE_TIMEOUT: Duration = Duration::from_secs(90);
const MAX_SSE_BUFFER: usize = 1024 * 1024;
const MAX_STREAM_BYTES: usize = 32 * 1024 * 1024;
const MAX_ERROR_BODY: usize = 64 * 1024;

pub(crate) fn error_message_from_body(status: u16, body: &str) -> String {
    let detail = serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|v| {
            let e = v.get("error").cloned().or_else(|| v.get(0).and_then(|x| x.get("error")).cloned())?;
            e.get("message")
                .and_then(|m| m.as_str())
                .map(|s| s.to_string())
                .or_else(|| e.as_str().map(|s| s.to_string()))
        })
        .unwrap_or_else(|| body.chars().take(300).collect());
    let hint = match status {
        401 | 403 => " Check the API key in Settings.",
        404 => " Check the Base URL and model in Settings.",
        429 => " Rate limit or quota reached.",
        _ => "",
    };
    format!("The provider returned HTTP {}: {}.{}", status, detail.trim(), hint)
}

pub fn build_request_body(model: &str, system: &str, history: &[ChatMessage]) -> Value {
    let mut msgs = vec![json!({"role": "system", "content": system})];
    for m in history {
        msgs.push(json!({"role": m.role, "content": m.content}));
    }
    json!({"model": model, "messages": msgs, "stream": true})
}

fn sanitize_history(messages: Vec<ChatMessage>) -> Vec<ChatMessage> {
    let filtered: Vec<ChatMessage> = messages
        .into_iter()
        .filter(|m| (m.role == "user" || m.role == "assistant") && !m.content.trim().is_empty())
        .collect();
    prompt::trim_history(&filtered, |m| m.role == "assistant")
}

#[derive(Default)]
struct StreamState {
    finished: bool,
}

type Sink<'a> = &'a mut dyn FnMut(AssistantEvent) -> bool;

fn handle_item(item: SseItem, send: Sink, state: &mut StreamState) -> Result<(), String> {
    match item {
        SseItem::Done => {
            state.finished = true;
            Ok(())
        }
        SseItem::Data(data) => {
            if let Some(msg) = extract_stream_error(&data) {
                return Err(format!("The provider reported an error: {}", msg));
            }
            if let Some(text) = extract_delta(&data) {
                if !send(AssistantEvent::Delta { text }) {
                    return Err("The window stopped listening".into());
                }
            }
            if has_finish_reason(&data) {
                state.finished = true;
            }
            Ok(())
        }
    }
}

fn finalize(state: &StreamState) -> Result<(), String> {
    if state.finished {
        Ok(())
    } else {
        Err("The response was cut off".into())
    }
}

async fn next_with_timeout<S>(stream: &mut S, idle: Duration) -> Result<Option<S::Item>, String>
where
    S: futures_util::Stream + Unpin,
{
    tokio::time::timeout(idle, stream.next())
        .await
        .map_err(|_| format!("The provider stopped responding for {} seconds", idle.as_secs()))
}

#[derive(Default)]
pub struct AssistantState {
    current: Mutex<(u64, Option<watch::Sender<bool>>)>,
}

impl AssistantState {
    fn begin(&self) -> (u64, watch::Receiver<bool>) {
        let (tx, rx) = watch::channel(false);
        let mut guard = self.current.lock().unwrap_or_else(|e| e.into_inner());
        guard.0 += 1;
        if let Some(old) = guard.1.replace(tx) {
            let _ = old.send(true);
        }
        (guard.0, rx)
    }

    fn finish(&self, id: u64) {
        let mut guard = self.current.lock().unwrap_or_else(|e| e.into_inner());
        if guard.0 == id {
            guard.1 = None;
        }
    }

    pub fn cancel(&self) {
        let mut guard = self.current.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(tx) = guard.1.take() {
            let _ = tx.send(true);
        }
    }
}

async fn wait_cancelled(mut rx: watch::Receiver<bool>) {
    loop {
        if *rx.borrow_and_update() {
            return;
        }
        if rx.changed().await.is_err() {
            futures_util::future::pending::<()>().await;
        }
    }
}

async fn run(
    app: &AppHandle,
    messages: Vec<ChatMessage>,
    on_event: &Channel<AssistantEvent>,
    key: Option<String>,
    rec: &mut TraceDraft,
) -> Result<(), String> {
    let history = sanitize_history(messages);
    let query = history
        .iter()
        .rev()
        .find(|m| m.role == "user")
        .map(|m| m.content.clone())
        .ok_or_else(|| "There is no question to answer.".to_string())?;
    rec.question = query.clone();

    let cfg = settings::load_settings(app).agent;
    rec.model = cfg.model.trim().to_string();
    if key.is_none() && !settings::allows_empty_key(&cfg.preset) {
        return Err("No API key is set for the agent. Add it in Settings.".into());
    }
    if cfg.base_url.trim().is_empty() || cfg.model.trim().is_empty() {
        return Err("Base URL and model must be set in Settings.".into());
    }
    let base = settings::validate_base_url(&cfg.base_url)?;

    if let Err(e) = index::ensure_index(app).await {
        log::warn!("assistant index build failed: {}", e);
    }
    let found = match index::search_with_mode(app, &query, 5, index::SearchMode::Hybrid).await {
        Ok(o) => o,
        Err(e) => {
            log::warn!("assistant search failed: {}", e);
            index::SearchOutcome::default()
        }
    };
    rec.set_hits(&found);
    let chunks = found.chunks;
    let system = prompt::build_system_prompt(&chunks);
    let body = build_request_body(cfg.model.trim(), &system, &history);
    let url = format!("{}/chat/completions", base);

    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .build()
        .map_err(|e| e.to_string())?;
    let mut req = client.post(&url).header("Accept", "text/event-stream").json(&body);
    if let Some(k) = key.as_deref() {
        req = req.bearer_auth(k);
    }
    let resp = match tokio::time::timeout(IDLE_TIMEOUT, req.send()).await {
        Ok(r) => r.map_err(|e| format!("Could not reach the provider: {}", e.without_url()))?,
        Err(_) => return Err("The provider did not respond in time".into()),
    };

    let status = resp.status();
    if !status.is_success() {
        let text = settings::read_limited(resp, MAX_ERROR_BODY, true).await.unwrap_or_default();
        return Err(error_message_from_body(status.as_u16(), &text));
    }

    let mut send = |ev: AssistantEvent| {
        if let AssistantEvent::Delta { text } = &ev {
            rec.on_delta(text);
        }
        on_event.send(ev).is_ok()
    };
    let mut parser = SseParser::new();
    let mut stream = Box::pin(resp.bytes_stream());
    let mut state = StreamState::default();
    let mut total = 0usize;
    while !state.finished {
        let Some(chunk) = next_with_timeout(&mut stream, IDLE_TIMEOUT).await? else {
            break;
        };
        let bytes = chunk.map_err(|e| format!("The stream was interrupted: {}", e.without_url()))?;
        total += bytes.len();
        if total > MAX_STREAM_BYTES {
            return Err("The provider response is too large".into());
        }
        for item in parser.push(&bytes) {
            handle_item(item, &mut send, &mut state)?;
            if state.finished {
                break;
            }
        }
        if parser.buffered() > MAX_SSE_BUFFER {
            return Err("The provider sent an oversized event".into());
        }
    }
    if !state.finished {
        for item in parser.finish() {
            handle_item(item, &mut send, &mut state)?;
        }
    }
    finalize(&state)?;

    let sources = prompt::unique_sources(&chunks);
    if !send(AssistantEvent::Sources { sources }) || !send(AssistantEvent::Done) {
        return Err("The window stopped listening".into());
    }
    Ok(())
}

#[tauri::command]
pub async fn assistant_ask(
    app: AppHandle,
    state: State<'_, AssistantState>,
    traces: State<'_, TraceStore>,
    messages: Vec<ChatMessage>,
    on_event: Channel<AssistantEvent>,
) -> Result<(), String> {
    let (id, cancel) = state.begin();
    let mut rec = TraceDraft::new();
    let key = match settings::api_key_async("agent").await {
        Ok(k) => k,
        Err(message) => {
            state.finish(id);
            rec.model = settings::load_settings(&app).agent.model.trim().to_string();
            traces.push(rec.finish("error", Some(message.clone())));
            let _ = on_event.send(AssistantEvent::Error { message });
            return Ok(());
        }
    };
    let secret = key.clone().unwrap_or_default();
    let outcome = {
        let work = Box::pin(run(&app, messages, &on_event, key, &mut rec));
        let cancelled = Box::pin(wait_cancelled(cancel));
        match futures_util::future::select(work, cancelled).await {
            futures_util::future::Either::Left((result, _)) => Some(result),
            futures_util::future::Either::Right(_) => None,
        }
    };
    state.finish(id);
    match outcome {
        Some(Ok(())) => {
            traces.push(rec.finish("ok", None));
        }
        Some(Err(message)) => {
            let message = settings::redact(message, &secret);
            traces.push(rec.finish("error", Some(message.clone())));
            let _ = on_event.send(AssistantEvent::Error { message });
        }
        None => {
            traces.push(rec.finish("cancelled", None));
            let _ = on_event.send(AssistantEvent::Error {
                message: "Cancelled".into(),
            });
        }
    }
    Ok(())
}

#[tauri::command]
pub fn assistant_cancel(state: State<'_, AssistantState>) -> Result<(), String> {
    state.cancel();
    Ok(())
}

#[cfg(test)]
mod tests;
