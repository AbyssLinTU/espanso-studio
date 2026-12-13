use serde::{Deserialize, Serialize};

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
