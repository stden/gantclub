//! Local Ollama LLM runtime inventory and active-memory inspection.

use std::{collections::HashMap, time::Duration};

use serde::{Deserialize, Serialize};
use url::Url;

use crate::config::MemberEnv;

/// Default local Ollama HTTP endpoint (loopback-only).
pub const DEFAULT_OLLAMA_URL: &str = "http://127.0.0.1:11434";

/// Installed local LLM model metadata combined with active runtime state.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LocalLlmModel {
    pub name: String,
    pub size_bytes: u64,
    pub modified_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub family: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parameter_size: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quantization: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub context_length: Option<u64>,
    pub capabilities: Vec<String>,
    pub running: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vram_bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
}

/// Summary catalog of all locally installed Ollama models.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LocalLlmCatalog {
    pub available: bool,
    pub total_local: usize,
    pub running_count: usize,
    pub total_size_bytes: u64,
    pub models: Vec<LocalLlmModel>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct RawModelDetails {
    #[serde(default)]
    family: Option<String>,
    #[serde(default)]
    parameter_size: Option<String>,
    #[serde(default)]
    quantization_level: Option<String>,
    #[serde(default)]
    context_length: Option<u64>,
    #[serde(default)]
    runner: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RawTagModel {
    name: String,
    #[serde(default)]
    modified_at: String,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    remote_host: Option<String>,
    #[serde(default)]
    details: RawModelDetails,
    #[serde(default)]
    capabilities: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct RawTagsResponse {
    #[serde(default)]
    models: Vec<RawTagModel>,
}

#[derive(Debug, Deserialize)]
struct RawPsModel {
    name: String,
    #[serde(default)]
    size_vram: Option<u64>,
    #[serde(default)]
    context_length: Option<u64>,
    #[serde(default)]
    runner: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct RawPsResponse {
    #[serde(default)]
    models: Vec<RawPsModel>,
}

/// Validate that an Ollama base URL strictly targets HTTP on a loopback host.
#[must_use]
pub fn is_loopback_ollama_url(raw: &str) -> bool {
    let Ok(parsed) = Url::parse(raw.trim()) else {
        return false;
    };
    if parsed.scheme() != "http" {
        return false;
    }
    matches!(
        parsed.host_str(),
        Some("127.0.0.1" | "localhost" | "[::1]" | "::1")
    )
}

fn non_empty(raw: Option<String>) -> Option<String> {
    raw.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

fn normalize_capabilities(raw: Vec<String>) -> Vec<String> {
    let mut caps: Vec<String> = raw
        .into_iter()
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty())
        .collect();
    caps.dedup();
    caps
}

fn merge_ollama_payloads(tags: RawTagsResponse, ps: Option<RawPsResponse>) -> LocalLlmCatalog {
    let active_map: HashMap<String, RawPsModel> = ps
        .unwrap_or_default()
        .models
        .into_iter()
        .map(|m| (m.name.clone(), m))
        .collect();

    let mut models: Vec<LocalLlmModel> = tags
        .models
        .into_iter()
        .filter(|m| {
            let has_remote_host = m
                .remote_host
                .as_deref()
                .is_some_and(|h| !h.trim().is_empty());
            !has_remote_host && !m.name.trim().ends_with(":cloud")
        })
        .map(|m| {
            let active = active_map.get(&m.name);
            let running = active.is_some();
            let vram_bytes = active.and_then(|a| a.size_vram);
            let context_length = active
                .and_then(|a| a.context_length)
                .or(m.details.context_length)
                .filter(|&c| c > 0);
            let runner = active
                .and_then(|a| non_empty(a.runner.clone()))
                .or_else(|| non_empty(m.details.runner));

            LocalLlmModel {
                name: m.name,
                size_bytes: m.size,
                modified_at: m.modified_at,
                family: non_empty(m.details.family),
                parameter_size: non_empty(m.details.parameter_size),
                quantization: non_empty(m.details.quantization_level),
                context_length,
                capabilities: normalize_capabilities(m.capabilities),
                running,
                vram_bytes,
                runner,
            }
        })
        .collect();

    models.sort_by(|a, b| {
        b.running
            .cmp(&a.running)
            .then_with(|| b.size_bytes.cmp(&a.size_bytes))
            .then_with(|| a.name.cmp(&b.name))
    });

    let total_local = models.len();
    let running_count = models.iter().filter(|m| m.running).count();
    let total_size_bytes = models.iter().map(|m| m.size_bytes).sum();

    LocalLlmCatalog {
        available: true,
        total_local,
        running_count,
        total_size_bytes,
        models,
        error: None,
    }
}

/// Async HTTP client for inspecting the local Ollama daemon.
#[derive(Debug, Clone)]
pub struct OllamaClient {
    base_url: String,
    http: reqwest::Client,
}

impl OllamaClient {
    /// Construct from `OLLAMA_BASE_URL` env setting (strictly constrained to loopback HTTP).
    #[must_use]
    pub fn from_env(env: &MemberEnv) -> Self {
        let base_url = env
            .get("OLLAMA_BASE_URL")
            .filter(|url| is_loopback_ollama_url(url))
            .map(|url| url.trim_end_matches('/').to_string())
            .unwrap_or_else(|| DEFAULT_OLLAMA_URL.to_string());
        Self::with_base_url(base_url)
    }

    /// Construct with an explicit base URL (used in tests).
    #[must_use]
    pub fn with_base_url(base_url: String) -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(3))
            .build()
            .expect("static reqwest client build");
        Self {
            base_url: base_url.trim_end_matches('/').to_string(),
            http,
        }
    }

    async fn fetch_json<T: serde::de::DeserializeOwned>(&self, path: &str) -> Result<T, String> {
        let url = format!("{}{}", self.base_url, path);
        let resp = self
            .http
            .get(&url)
            .send()
            .await
            .map_err(|e| format!("Ollama unreachable: {e}"))?;
        let status = resp.status();
        if !status.is_success() {
            return Err(format!("Ollama returned HTTP {status}"));
        }
        resp.json::<T>()
            .await
            .map_err(|e| format!("Invalid Ollama response: {e}"))
    }

    /// Query installed local models (`/api/tags`) and currently loaded models (`/api/ps`).
    pub async fn list_local_models(&self) -> LocalLlmCatalog {
        let (tags_res, ps_res) = tokio::join!(
            self.fetch_json::<RawTagsResponse>("/api/tags"),
            self.fetch_json::<RawPsResponse>("/api/ps"),
        );
        match tags_res {
            Ok(tags) => merge_ollama_payloads(tags, ps_res.ok()),
            Err(err) => LocalLlmCatalog {
                available: false,
                total_local: 0,
                running_count: 0,
                total_size_bytes: 0,
                models: Vec::new(),
                error: Some(err),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use wiremock::{
        matchers::{method, path},
        Mock, MockServer, ResponseTemplate,
    };

    use super::*;

    #[test]
    fn validates_loopback_urls_and_env_override() {
        assert!(is_loopback_ollama_url("http://127.0.0.1:11434"));
        assert!(is_loopback_ollama_url("http://localhost:11434/"));
        assert!(is_loopback_ollama_url("http://[::1]:11434"));
        assert!(!is_loopback_ollama_url("https://127.0.0.1:11434"));
        assert!(!is_loopback_ollama_url("http://192.168.1.10:11434"));
        assert!(!is_loopback_ollama_url("http://example.com:11434"));
        assert!(!is_loopback_ollama_url("not-a-url"));

        let default_client = OllamaClient::from_env(&MemberEnv::from_map(HashMap::new()));
        assert_eq!(default_client.base_url, DEFAULT_OLLAMA_URL);

        let local_client = OllamaClient::from_env(&MemberEnv::from_map(HashMap::from([(
            "OLLAMA_BASE_URL".to_string(),
            "http://localhost:11435/".to_string(),
        )])));
        assert_eq!(local_client.base_url, "http://localhost:11435");

        let blocked_client = OllamaClient::from_env(&MemberEnv::from_map(HashMap::from([(
            "OLLAMA_BASE_URL".to_string(),
            "https://evil.example/ollama".to_string(),
        )])));
        assert_eq!(blocked_client.base_url, DEFAULT_OLLAMA_URL);
    }

    #[tokio::test]
    async fn lists_local_models_filters_cloud_and_merges_active_ps_state() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/tags"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "models": [
                    {
                        "name": "glm-5.2:cloud",
                        "modified_at": "2026-08-01T00:00:00Z",
                        "size": 290,
                        "remote_host": "https://ollama.com",
                        "details": { "family": "", "parameter_size": "756B", "quantization_level": "" },
                        "capabilities": ["completion"]
                    },
                    {
                        "name": "muse-glimmer-1.5:30b",
                        "modified_at": "2026-12-21T10:03:59Z",
                        "size": 19234564765u64,
                        "details": {
                            "family": "muse-glimmer",
                            "parameter_size": "27.9B",
                            "quantization_level": "Q4_K_S",
                            "context_length": 1048576,
                            "runner": "llamacpp"
                        },
                        "capabilities": ["completion", "vision", "tools"]
                    },
                    {
                        "name": "qwen3:30b-a3b",
                        "modified_at": "2026-08-10T10:00:00Z",
                        "size": 18556699314u64,
                        "details": {
                            "family": "qwen3moe",
                            "parameter_size": "30.5B",
                            "quantization_level": "Q4_K_M",
                            "context_length": 262144
                        },
                        "capabilities": ["completion", "tools", "thinking"]
                    },
                    {
                        "name": "zeta:4b",
                        "modified_at": "2026-08-05T00:00:00Z",
                        "size": 3000000000u64,
                        "details": {}
                    },
                    {
                        "name": "alpha:4b",
                        "modified_at": "2026-08-05T00:00:00Z",
                        "size": 3000000000u64,
                        "details": {}
                    },
                    {
                        "name": "other:cloud",
                        "size": 100,
                        "details": {}
                    }
                ]
            })))
            .mount(&server)
            .await;

        Mock::given(method("GET"))
            .and(path("/api/ps"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "models": [
                    {
                        "name": "qwen3:30b-a3b",
                        "size_vram": 0,
                        "context_length": 16384,
                        "runner": "llamacpp"
                    }
                ]
            })))
            .mount(&server)
            .await;

        let client = OllamaClient::with_base_url(server.uri());
        let catalog = client.list_local_models().await;
        assert!(catalog.available);
        assert_eq!(catalog.total_local, 4);
        assert_eq!(catalog.running_count, 1);
        assert_eq!(
            catalog.total_size_bytes,
            19_234_564_765 + 18_556_699_314 + 6_000_000_000
        );
        assert!(catalog.error.is_none());

        // Running model sorts first despite slightly smaller size, then non-running by size desc & name asc
        assert_eq!(catalog.models[0].name, "qwen3:30b-a3b");
        assert!(catalog.models[0].running);
        assert_eq!(catalog.models[0].vram_bytes, Some(0));
        assert_eq!(catalog.models[0].context_length, Some(16384));
        assert_eq!(catalog.models[0].runner.as_deref(), Some("llamacpp"));

        assert_eq!(catalog.models[1].name, "muse-glimmer-1.5:30b");
        assert!(!catalog.models[1].running);
        assert_eq!(catalog.models[1].vram_bytes, None);
        assert_eq!(catalog.models[1].context_length, Some(1_048_576));
        assert_eq!(catalog.models[2].name, "alpha:4b");
        assert_eq!(catalog.models[3].name, "zeta:4b");
    }

    #[tokio::test]
    async fn handles_ps_error_tags_error_bad_json_and_unreachable_daemon() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/tags"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "models": [
                    {
                        "name": "gemma3:4b",
                        "size": 3350272403u64,
                        "details": { "family": "gemma3" }
                    }
                ]
            })))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/ps"))
            .respond_with(ResponseTemplate::new(500))
            .mount(&server)
            .await;

        let client = OllamaClient::with_base_url(server.uri());
        let ok_without_ps = client.list_local_models().await;
        assert!(ok_without_ps.available);
        assert_eq!(ok_without_ps.total_local, 1);
        assert_eq!(ok_without_ps.running_count, 0);

        let err_server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/tags"))
            .respond_with(ResponseTemplate::new(503))
            .mount(&err_server)
            .await;
        let http_err = OllamaClient::with_base_url(err_server.uri())
            .list_local_models()
            .await;
        assert!(!http_err.available);
        assert!(http_err.error.as_deref().unwrap_or("").contains("HTTP 503"));

        let bad_json_server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/tags"))
            .respond_with(ResponseTemplate::new(200).set_body_string("not-json"))
            .mount(&bad_json_server)
            .await;
        let json_err = OllamaClient::with_base_url(bad_json_server.uri())
            .list_local_models()
            .await;
        assert!(!json_err.available);
        assert!(json_err
            .error
            .as_deref()
            .unwrap_or("")
            .contains("Invalid Ollama response"));

        let unused_port = {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            listener.local_addr().unwrap().port()
        };
        let unreachable = OllamaClient::with_base_url(format!("http://127.0.0.1:{unused_port}"))
            .list_local_models()
            .await;
        assert!(!unreachable.available);
        assert!(unreachable
            .error
            .as_deref()
            .unwrap_or("")
            .contains("Ollama unreachable"));
    }
}
