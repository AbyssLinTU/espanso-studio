use crate::settings::{self, allows_empty_key, redact, ProviderConfig};
use serde_json::{json, Value};
use std::time::Duration;
use tauri::AppHandle;

const MAX_BODY_BYTES: usize = 8 * 1024 * 1024;

fn endpoint(base_url: &str, path: &str) -> String {
    format!("{}/{}", base_url.trim().trim_end_matches('/'), path)
}

fn request_body(kind: &str, model: &str) -> Value {
    if kind == "embeddings" {
        json!({ "model": model, "input": "ping" })
    } else {
        json!({
            "model": model,
            "messages": [{ "role": "user", "content": "Reply with the word ok." }],
            "max_tokens": 8
        })
    }
}

fn provider_message(body: &str) -> String {
    let parsed: Option<Value> = serde_json::from_str(body).ok();
    let from_json = parsed.as_ref().and_then(|v| {
        v.pointer("/error/message")
            .or_else(|| v.get("message"))
            .or_else(|| v.get("error").filter(|e| e.is_string()))
            .and_then(|m| m.as_str())
            .map(|s| s.to_string())
    });
    let text = from_json.unwrap_or_else(|| body.trim().to_string());
    let single: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if single.chars().count() > 300 {
        let cut: String = single.chars().take(300).collect();
        format!("{}...", cut)
    } else {
        single
    }
}

fn check_response(kind: &str, body: &str) -> Result<String, String> {
    let v: Value = serde_json::from_str(body).map_err(|_| "Unexpected response from provider".to_string())?;
    if kind == "embeddings" {
        let dim = v
            .pointer("/data/0/embedding")
            .and_then(|e| e.as_array())
            .map(|a| a.len())
            .ok_or_else(|| "Response has no embedding data".to_string())?;
        Ok(format!("Connection OK, embedding size {}", dim))
    } else if v.get("choices").and_then(|c| c.as_array()).map_or(false, |c| !c.is_empty()) {
        Ok("Connection OK".to_string())
    } else {
        Err("Response has no completion choices".to_string())
    }
}

async fn run(kind: &str, cfg: &ProviderConfig, key: Option<String>) -> Result<String, String> {
    if cfg.base_url.trim().is_empty() {
        return Err("Base URL is empty".into());
    }
    if cfg.model.trim().is_empty() {
        return Err("Model is empty".into());
    }
    if key.is_none() && !allows_empty_key(&cfg.preset) {
        return Err("API key is not set".into());
    }
    let key_text = key.clone().unwrap_or_default();
    let base = settings::validate_base_url(&cfg.base_url).map_err(|e| redact(e, &key_text))?;
    let path = if kind == "embeddings" { "embeddings" } else { "chat/completions" };
    let url = endpoint(&base, path);
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| e.to_string())?;
    let mut req = client.post(&url).json(&request_body(kind, cfg.model.trim()));
    if let Some(k) = key {
        req = req.bearer_auth(k);
    }
    let resp = req.send().await.map_err(|e| {
        let msg = if e.is_timeout() {
            "Request timed out after 20 seconds".to_string()
        } else if e.is_connect() {
            format!("Cannot connect to {}", cfg.base_url.trim())
        } else {
            "Request failed".to_string()
        };
        redact(msg, &key_text)
    })?;
    let status = resp.status();
    let body = settings::read_limited(resp, MAX_BODY_BYTES, !status.is_success())
        .await
        .map_err(|e| redact(e, &key_text))?;
    if !status.is_success() {
        let msg = provider_message(&body);
        let msg = if msg.is_empty() { "no message".to_string() } else { msg };
        return Err(redact(format!("HTTP {}: {}", status.as_u16(), msg), &key_text));
    }
    check_response(kind, &body)
}

#[tauri::command]
pub async fn test_connection(app: AppHandle, kind: String) -> Result<String, String> {
    let settings = settings::load_settings(&app);
    let cfg = match kind.as_str() {
        "agent" => settings.agent,
        "embeddings" => settings.embeddings,
        _ => return Err(format!("Unknown connection kind: {}", kind)),
    };
    let key = settings::api_key_async(&kind).await?;
    run(&kind, &cfg, key).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endpoint_trims_slashes() {
        assert_eq!(endpoint(" http://localhost:11434/v1/ ", "embeddings"), "http://localhost:11434/v1/embeddings");
    }

    #[test]
    fn plain_http_remote_is_refused_without_leaking_key() {
        let cfg = ProviderConfig {
            preset: "openai".into(),
            base_url: "http://example.com/v1".into(),
            model: "m".into(),
        };
        let e = tauri::async_runtime::block_on(run("agent", &cfg, Some("sk-secret".into()))).unwrap_err();
        assert!(e.contains("Refusing to send an API key over plain http"));
        assert!(!e.contains("sk-secret"));
    }

    #[test]
    fn keyless_preset_runs_past_key_check() {
        let cfg = ProviderConfig {
            preset: "ollama".into(),
            base_url: "http://example.com/v1".into(),
            model: "m".into(),
        };
        let e = tauri::async_runtime::block_on(run("agent", &cfg, None)).unwrap_err();
        assert!(e.contains("plain http"));
    }

    #[test]
    fn extracts_provider_message() {
        assert_eq!(provider_message(r#"{"error":{"message":"bad key"}}"#), "bad key");
        assert_eq!(provider_message(r#"{"error":"nope"}"#), "nope");
        assert_eq!(provider_message("plain  text\nhere"), "plain text here");
    }

    #[test]
    fn long_message_is_cut() {
        let long = "a".repeat(500);
        assert!(provider_message(&long).chars().count() <= 303);
    }

    #[test]
    fn validates_responses() {
        assert!(check_response("agent", r#"{"choices":[{}]}"#).is_ok());
        assert!(check_response("agent", r#"{"choices":[]}"#).is_err());
        let ok = check_response("embeddings", r#"{"data":[{"embedding":[0.1,0.2]}]}"#).unwrap();
        assert!(ok.contains('2'));
        assert!(check_response("embeddings", "{}").is_err());
    }

    #[test]
    fn body_shapes() {
        assert_eq!(request_body("agent", "m")["max_tokens"], 8);
        assert_eq!(request_body("embeddings", "m")["input"], "ping");
    }
}
