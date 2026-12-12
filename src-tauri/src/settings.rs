use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

const KEYRING_SERVICE: &str = "espanso-studio";

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct ProviderConfig {
    pub preset: String,
    pub base_url: String,
    pub model: String,
}

impl Default for ProviderConfig {
    fn default() -> Self {
        ProviderConfig {
            preset: "openai".into(),
            base_url: "https://api.openai.com/v1".into(),
            model: "gpt-4o-mini".into(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub agent: ProviderConfig,
    pub embeddings: ProviderConfig,
    pub include_macros: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            agent: ProviderConfig::default(),
            embeddings: ProviderConfig {
                preset: "openai".into(),
                base_url: "https://api.openai.com/v1".into(),
                model: "text-embedding-3-small".into(),
            },
            include_macros: false,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsView {
    pub settings: Settings,
    pub agent_key_set: bool,
    pub embeddings_key_set: bool,
}

pub fn allows_empty_key(preset: &str) -> bool {
    matches!(preset, "ollama" | "custom")
}

pub fn redact(text: String, key: &str) -> String {
    if key.is_empty() {
        text
    } else {
        text.replace(key, "[hidden]")
    }
}

fn is_loopback_host(host: &str) -> bool {
    let bare = host.trim_start_matches('[').trim_end_matches(']');
    if bare.eq_ignore_ascii_case("localhost") {
        return true;
    }
    bare.parse::<std::net::IpAddr>().map(|ip| ip.is_loopback()).unwrap_or(false)
}

pub fn validate_base_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    let url = reqwest::Url::parse(trimmed).map_err(|_| "Base URL is not a valid URL".to_string())?;
    let host = url.host_str().ok_or_else(|| "Base URL has no host".to_string())?;
    match url.scheme() {
        "https" => {}
        "http" => {
            if !is_loopback_host(host) {
                return Err("Refusing to send an API key over plain http".into());
            }
        }
        _ => return Err("Base URL must start with http:// or https://".into()),
    }
    Ok(trimmed.trim_end_matches('/').to_string())
}

pub async fn read_limited(resp: reqwest::Response, max: usize, truncate: bool) -> Result<String, String> {
    if !truncate {
        if let Some(len) = resp.content_length() {
            if len > max as u64 {
                return Err("The provider response is too large".into());
            }
        }
    }
    let mut stream = Box::pin(resp.bytes_stream());
    let mut buf: Vec<u8> = Vec::new();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| format!("Could not read the provider response: {}", e.without_url()))?;
        if buf.len() + chunk.len() > max {
            if truncate {
                let room = max - buf.len();
                buf.extend_from_slice(&chunk[..room]);
                break;
            }
            return Err("The provider response is too large".into());
        }
        buf.extend_from_slice(&chunk);
    }
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

fn settings_path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_config_dir().map_err(|e| e.to_string())?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join("settings.json"))
}

pub fn parse_settings(text: &str) -> Option<Settings> {
    serde_json::from_str(text).ok()
}

pub fn load_settings(app: &AppHandle) -> Settings {
    let Some(path) = settings_path(app).ok() else {
        return Settings::default();
    };
    let Ok(text) = fs::read_to_string(&path) else {
        return Settings::default();
    };
    match parse_settings(&text) {
        Some(s) => s,
        None => {
            log::warn!("settings.json could not be parsed, using defaults until the next save");
            Settings::default()
        }
    }
}

fn entry(kind: &str) -> Result<keyring::Entry, String> {
    match kind {
        "agent" | "embeddings" => keyring::Entry::new(KEYRING_SERVICE, kind).map_err(|e| e.to_string()),
        _ => Err(format!("Unknown key kind: {}", kind)),
    }
}

pub fn api_key(kind: &str) -> Result<Option<String>, String> {
    match entry(kind)?.get_password() {
        Ok(v) if !v.is_empty() => Ok(Some(v)),
        Ok(_) => Ok(None),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

async fn blocking<T, F>(f: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, String> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| e.to_string())?
}

pub async fn api_key_async(kind: &str) -> Result<Option<String>, String> {
    let kind = kind.to_string();
    blocking(move || api_key(&kind)).await
}

#[tauri::command]
pub async fn get_settings(app: AppHandle) -> Result<SettingsView, String> {
    let settings = load_settings(&app);
    let (agent, embeddings) = blocking(|| {
        Ok((
            api_key("agent").unwrap_or(None).is_some(),
            api_key("embeddings").unwrap_or(None).is_some(),
        ))
    })
    .await?;
    Ok(SettingsView {
        settings,
        agent_key_set: agent,
        embeddings_key_set: embeddings,
    })
}

#[tauri::command]
pub fn save_settings(app: AppHandle, settings: Settings) -> Result<(), String> {
    let json = serde_json::to_string_pretty(&settings).map_err(|e| e.to_string())?;
    let path = settings_path(&app)?;
    if let Ok(existing) = fs::read_to_string(&path) {
        if parse_settings(&existing).is_none() {
            let _ = fs::copy(&path, path.with_extension("json.bak"));
        }
    }
    fs::write(path, json).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn set_api_key(kind: String, key: String) -> Result<(), String> {
    let key = key.trim().to_string();
    if key.is_empty() {
        return Err("API key is empty".into());
    }
    blocking(move || entry(&kind)?.set_password(&key).map_err(|e| e.to_string())).await
}

#[tauri::command]
pub async fn clear_api_key(kind: String) -> Result<(), String> {
    blocking(move || match entry(&kind)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(e.to_string()),
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_json_keeps_other_defaults() {
        let s = parse_settings(r#"{"agent":{"model":"x"}}"#).unwrap();
        assert_eq!(s.agent.model, "x");
        assert_eq!(s.agent.base_url, "https://api.openai.com/v1");
        assert_eq!(s.embeddings.model, "text-embedding-3-small");
        assert!(!s.include_macros);
        let s = parse_settings(r#"{"includeMacros":true}"#).unwrap();
        assert!(s.include_macros);
        assert_eq!(s.agent.preset, "openai");
    }

    #[test]
    fn unparsable_json_is_rejected() {
        assert!(parse_settings("{not json").is_none());
        assert!(parse_settings("").is_none());
    }

    #[test]
    fn key_optional_for_ollama_and_custom() {
        assert!(allows_empty_key("ollama"));
        assert!(allows_empty_key("custom"));
        assert!(!allows_empty_key("openai"));
    }

    #[test]
    fn redacts_key() {
        assert_eq!(redact("token sk-1 leaked".into(), "sk-1"), "token [hidden] leaked");
        assert_eq!(redact("plain".into(), ""), "plain");
    }

    #[test]
    fn base_url_accepts_https_and_loopback_http() {
        assert_eq!(validate_base_url(" https://api.openai.com/v1/ ").unwrap(), "https://api.openai.com/v1");
        assert!(validate_base_url("http://localhost:11434/v1").is_ok());
        assert!(validate_base_url("http://127.0.0.1:8080").is_ok());
        assert!(validate_base_url("http://[::1]:8080/v1").is_ok());
    }

    #[test]
    fn base_url_rejects_plain_http_and_other_schemes() {
        let e = validate_base_url("http://example.com/v1").unwrap_err();
        assert!(e.contains("Refusing to send an API key over plain http"));
        assert!(validate_base_url("http://192.168.1.5/v1").is_err());
        assert!(validate_base_url("ftp://localhost/v1").is_err());
        assert!(validate_base_url("not a url").is_err());
        assert!(validate_base_url("").is_err());
    }
}
