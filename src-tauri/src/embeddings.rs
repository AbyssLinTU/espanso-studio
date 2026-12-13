use crate::settings;
use serde_json::{json, Value};
use std::time::Duration;

pub const BATCH_SIZE: usize = 64;
const MAX_RESPONSE_BYTES: usize = 64 * 1024 * 1024;
const MAX_ERROR_BYTES: usize = 64 * 1024;

fn endpoint(base_url: &str) -> String {
    format!("{}/embeddings", base_url.trim().trim_end_matches('/'))
}

async fn embed_batch(
    client: &reqwest::Client,
    base_url: &str,
    model: &str,
    key: Option<&str>,
    inputs: &[String],
) -> Result<Vec<Vec<f32>>, String> {
    let mut req = client
        .post(endpoint(base_url))
        .json(&json!({ "model": model, "input": inputs }));
    if let Some(k) = key {
        req = req.bearer_auth(k);
    }
    let resp = req.send().await.map_err(|e| {
        if e.is_timeout() {
            "Embeddings request timed out".to_string()
        } else {
            format!("Embeddings request failed: {}", e.without_url())
        }
    })?;
    let status = resp.status();
    if !status.is_success() {
        let body = settings::read_limited(resp, MAX_ERROR_BYTES, true).await.unwrap_or_default();
        let snippet: String = body.chars().take(300).collect();
        return Err(format!("Embeddings provider returned {}: {}", status, snippet));
    }
    let body = settings::read_limited(resp, MAX_RESPONSE_BYTES, false).await?;
    parse_embeddings(&body, inputs.len())
}

pub fn parse_embeddings(body: &str, expected: usize) -> Result<Vec<Vec<f32>>, String> {
    let v: Value = serde_json::from_str(body).map_err(|e| format!("Invalid embeddings response: {}", e))?;
    let data = v
        .get("data")
        .and_then(|d| d.as_array())
        .ok_or_else(|| "Embeddings response has no data array".to_string())?;
    let mut rows: Vec<(usize, Vec<f32>)> = Vec::with_capacity(data.len());
    for (pos, item) in data.iter().enumerate() {
        let idx = item.get("index").and_then(|i| i.as_u64()).map(|i| i as usize).unwrap_or(pos);
        let emb = item
            .get("embedding")
            .and_then(|e| e.as_array())
            .ok_or_else(|| "Embeddings item has no embedding".to_string())?
            .iter()
            .map(|x| x.as_f64().map(|f| f as f32).ok_or_else(|| "Non numeric embedding value".to_string()))
            .collect::<Result<Vec<f32>, String>>()?;
        rows.push((idx, emb));
    }
    rows.sort_by_key(|(i, _)| *i);
    if rows.len() != expected {
        return Err(format!(
            "Embeddings provider returned {} vectors for {} inputs",
            rows.len(),
            expected
        ));
    }
    Ok(rows.into_iter().map(|(_, e)| e).collect())
}

pub async fn embed_all(
    base_url: &str,
    model: &str,
    key: Option<&str>,
    inputs: &[String],
    timeout: Duration,
) -> Result<Vec<Vec<f32>>, String> {
    let secret = key.unwrap_or("").to_string();
    let run = async {
        let base = settings::validate_base_url(base_url)?;
        let client = reqwest::Client::builder()
            .timeout(timeout)
            .build()
            .map_err(|e| e.to_string())?;
        let mut out = Vec::with_capacity(inputs.len());
        for batch in inputs.chunks(BATCH_SIZE) {
            out.extend(embed_batch(&client, &base, model, key, batch).await?);
        }
        Ok::<_, String>(out)
    };
    run.await.map_err(|e| settings::redact(e, &secret))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_orders_by_index() {
        let body = r#"{"data":[{"index":1,"embedding":[0.3,0.4]},{"index":0,"embedding":[0.1,0.2]}]}"#;
        let r = parse_embeddings(body, 2).unwrap();
        assert_eq!(r[0], vec![0.1f32, 0.2]);
        assert_eq!(r[1], vec![0.3f32, 0.4]);
    }

    #[test]
    fn rejects_count_mismatch() {
        let body = r#"{"data":[{"index":0,"embedding":[0.1]}]}"#;
        assert!(parse_embeddings(body, 2).is_err());
    }

    #[test]
    fn rejects_missing_data() {
        assert!(parse_embeddings("{}", 1).is_err());
    }

    #[test]
    fn endpoint_trims_slashes() {
        assert_eq!(endpoint(" http://localhost:11434/v1/ "), "http://localhost:11434/v1/embeddings");
    }

    #[test]
    fn refuses_plain_http_remote_before_sending() {
        let r = tauri::async_runtime::block_on(embed_all(
            "http://example.com/v1",
            "m",
            Some("sk-secret"),
            &["x".to_string()],
            Duration::from_secs(1),
        ));
        let e = r.unwrap_err();
        assert!(e.contains("plain http"));
        assert!(!e.contains("sk-secret"));
    }
}
