//! Optional, permission-gated AI debugging assistant module.
//!
//! Security rules:
//! - Never send project source or Logcat output to an external provider without explicit
//!   `user_consented: true`.
//! - Never store API keys in SQLite or plaintext config; resolve them via `SecretStore`.
//! - Always redact credentials from error messages and diagnostic logs.

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use droidforge_domain::{AiModelInfo, AiProviderConfig, AiProviderKind};
use droidforge_persistence::SecretStore;
use reqwest::Client;
use serde_json::{Value, json};
use thiserror::Error;

const DEFAULT_TIMEOUT: Duration = Duration::from_secs(45);

#[derive(Debug, Error)]
pub enum AiError {
    #[error(
        "explicit user consent is required before sending project files or logs to '{provider}'"
    )]
    ConsentRequired { provider: String },
    #[error("missing API key in credential vault for secret ref '{0}'")]
    MissingApiKey(String),
    #[error("provider '{provider}' returned HTTP {status}: {body}")]
    HttpStatus {
        provider: String,
        status: u16,
        body: String,
    },
    #[error("network error: {0}")]
    Network(String),
    #[error("invalid provider endpoint URL: {0}")]
    InvalidUrl(String),
    #[error("invalid response format from provider: {0}")]
    InvalidResponse(String),
    #[error("secret store error: {0}")]
    SecretStore(#[from] droidforge_persistence::PersistenceError),
}

/// Strip Google Gemini's optional `models/` resource prefix so URLs never double `models/models/`.
pub fn normalize_gemini_model_id(model: &str) -> &str {
    let trimmed = model.trim();
    trimmed.strip_prefix("models/").unwrap_or(trimmed)
}

/// Validate an AI endpoint URL and enforce HTTPS whenever API credentials are sent to non-loopback hosts.
pub fn validate_provider_base_url(
    raw: &str,
    enforce_https_remote: bool,
) -> Result<String, AiError> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Err(AiError::InvalidUrl("base URL cannot be empty".to_string()));
    }
    if trimmed.chars().any(char::is_whitespace) || trimmed.chars().any(char::is_control) {
        return Err(AiError::InvalidUrl(
            "base URL cannot contain whitespace or control characters".to_string(),
        ));
    }
    let (scheme, rest) = trimmed.split_once("://").ok_or_else(|| {
        AiError::InvalidUrl("base URL must start with https:// or http://".to_string())
    })?;
    let scheme_lower = scheme.to_ascii_lowercase();
    if scheme_lower != "https" && scheme_lower != "http" {
        return Err(AiError::InvalidUrl(format!(
            "unsupported URL scheme '{scheme}'; only https:// and http:// are allowed"
        )));
    }
    let authority = rest.split('/').next().unwrap_or("");
    if authority.is_empty() {
        return Err(AiError::InvalidUrl("missing host in base URL".to_string()));
    }
    let host_only = if authority.starts_with('[') {
        authority
            .split(']')
            .next()
            .unwrap_or(authority)
            .trim_start_matches('[')
    } else {
        authority.split(':').next().unwrap_or(authority)
    };
    let is_loopback = host_only.eq_ignore_ascii_case("localhost")
        || host_only == "127.0.0.1"
        || host_only == "::1";
    if enforce_https_remote && scheme_lower != "https" && !is_loopback {
        return Err(AiError::InvalidUrl(format!(
            "refusing to transmit API credentials over unencrypted http:// to non-local host '{host_only}'; use https://"
        )));
    }
    Ok(trimmed.to_string())
}

/// Request payload carrying an explicit user-consent flag.
#[derive(Debug, Clone)]
pub struct AiRequest {
    pub prompt: String,
    pub context: String,
    pub user_consented: bool,
}

/// Redact an API key or bearer secret from log/error strings.
pub fn redact_secret(text: &str, secret: &str) -> String {
    if secret.len() < 4 {
        return text.to_string();
    }
    text.replace(secret, "[REDACTED]")
}

/// Build a concise prompt for explaining a compiler/Gradle failure.
pub fn build_error_explanation_prompt(diagnostics: &str) -> String {
    format!(
        "Explain the root cause of the following Android/Gradle build error and propose the minimal fix:\n\n{diagnostics}"
    )
}

/// Build a concise prompt for analyzing an Android Logcat crash/ANR.
pub fn build_crash_analysis_prompt(logcat_excerpt: &str) -> String {
    format!(
        "Analyze this Android Logcat crash or ANR excerpt. Identify the likely exception, failing class/method, and concrete debugging steps:\n\n{logcat_excerpt}"
    )
}

/// Build a concise prompt for explaining selected editor code.
pub fn build_code_explanation_prompt(file_label: &str, code: &str) -> String {
    format!(
        "Explain what the following code from '{file_label}' does, flag any bugs or Android pitfalls, and suggest minimal improvements:\n\n```\n{code}\n```"
    )
}

/// Build the provider-specific chat endpoint URL and JSON request body.
pub fn build_request_url_and_body(
    provider: &AiProviderConfig,
    user_content: &str,
) -> (String, Value) {
    let base = provider
        .base_url
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| provider.kind.default_base_url())
        .trim_end_matches('/');

    match provider.kind {
        AiProviderKind::OpenAi | AiProviderKind::OpenAiCompatible => (
            format!("{base}/v1/chat/completions"),
            json!({
                "model": provider.default_model,
                "messages": [{ "role": "user", "content": user_content }],
            }),
        ),
        AiProviderKind::Gemini => (
            format!(
                "{base}/v1beta/models/{}:generateContent",
                normalize_gemini_model_id(&provider.default_model)
            ),
            json!({
                "contents": [{ "parts": [{ "text": user_content }] }],
            }),
        ),
        AiProviderKind::Anthropic => (
            format!("{base}/v1/messages"),
            json!({
                "model": provider.default_model,
                "max_tokens": 1024,
                "messages": [{ "role": "user", "content": user_content }],
            }),
        ),
        AiProviderKind::Ollama => (
            format!("{base}/api/chat"),
            json!({
                "model": provider.default_model,
                "stream": false,
                "messages": [{ "role": "user", "content": user_content }],
            }),
        ),
    }
}

/// Trait for permission-gated AI assistant clients.
#[async_trait]
pub trait AiAssistantClient: Send + Sync + std::fmt::Debug {
    async fn explain(
        &self,
        provider: &AiProviderConfig,
        request: AiRequest,
    ) -> Result<String, AiError>;

    async fn explain_with_timeout(
        &self,
        provider: &AiProviderConfig,
        request: AiRequest,
        timeout: Duration,
    ) -> Result<String, AiError>;

    async fn test_connection(
        &self,
        provider: &AiProviderConfig,
        timeout: Duration,
    ) -> Result<String, AiError>;

    async fn list_models(
        &self,
        provider: &AiProviderConfig,
        transient_api_key: Option<&str>,
        timeout: Duration,
    ) -> Result<Vec<AiModelInfo>, AiError>;

    async fn list_ollama_models(
        &self,
        base_url: &str,
        timeout: Duration,
    ) -> Result<Vec<String>, AiError>;
}

/// HTTP-backed client supporting OpenAI, Anthropic, Gemini, Ollama, and OpenAI-compatible APIs.
#[derive(Debug, Clone)]
pub struct HttpAiClient {
    http: Client,
    secrets: Arc<dyn SecretStore>,
}

impl HttpAiClient {
    pub fn new(secrets: Arc<dyn SecretStore>) -> Result<Self, AiError> {
        let http = Client::builder()
            .timeout(DEFAULT_TIMEOUT)
            .build()
            .map_err(|e| AiError::Network(e.to_string()))?;
        Ok(Self { http, secrets })
    }

    fn require_secret(&self, provider: &AiProviderConfig) -> Result<String, AiError> {
        self.secrets
            .get_secret(&provider.secret_ref)?
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| AiError::MissingApiKey(provider.secret_ref.clone()))
    }

    fn optional_secret(&self, provider: &AiProviderConfig) -> Result<Option<String>, AiError> {
        Ok(self
            .secrets
            .get_secret(&provider.secret_ref)?
            .filter(|s| !s.trim().is_empty()))
    }

    fn resolve_key(
        &self,
        provider: &AiProviderConfig,
        transient_api_key: Option<&str>,
    ) -> Result<Option<String>, AiError> {
        if let Some(raw) = transient_api_key
            && !raw.trim().is_empty()
        {
            return Ok(Some(raw.trim().to_string()));
        }
        match provider.kind {
            AiProviderKind::Ollama => Ok(None),
            AiProviderKind::OpenAiCompatible => self.optional_secret(provider),
            AiProviderKind::OpenAi | AiProviderKind::Anthropic | AiProviderKind::Gemini => {
                self.require_secret(provider).map(Some)
            }
        }
    }

    fn effective_base(provider: &AiProviderConfig) -> String {
        provider
            .base_url
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| provider.kind.default_base_url())
            .trim_end_matches('/')
            .to_string()
    }

    async fn execute_json_get(
        &self,
        provider_name: &str,
        url: String,
        kind: AiProviderKind,
        api_key: Option<&str>,
        timeout: Duration,
    ) -> Result<Value, AiError> {
        let redact_key = api_key.unwrap_or("");
        let mut req = self.http.get(url).timeout(timeout);
        if let Some(key) = api_key {
            req = match kind {
                AiProviderKind::OpenAi | AiProviderKind::OpenAiCompatible => req.bearer_auth(key),
                AiProviderKind::Anthropic => req
                    .header("x-api-key", key)
                    .header("anthropic-version", "2023-06-01"),
                AiProviderKind::Gemini => req.header("x-goog-api-key", key),
                AiProviderKind::Ollama => req,
            };
        }
        let resp = req
            .send()
            .await
            .map_err(|e| AiError::Network(redact_secret(&e.to_string(), redact_key)))?;
        let status = resp.status();
        let text = resp
            .text()
            .await
            .map_err(|e| AiError::Network(redact_secret(&e.to_string(), redact_key)))?;
        if !status.is_success() {
            return Err(AiError::HttpStatus {
                provider: provider_name.to_string(),
                status: status.as_u16(),
                body: redact_secret(&text, redact_key),
            });
        }
        serde_json::from_str(&text).map_err(|e| AiError::InvalidResponse(e.to_string()))
    }
}

#[async_trait]
impl AiAssistantClient for HttpAiClient {
    async fn explain(
        &self,
        provider: &AiProviderConfig,
        request: AiRequest,
    ) -> Result<String, AiError> {
        self.explain_with_timeout(provider, request, DEFAULT_TIMEOUT)
            .await
    }

    async fn explain_with_timeout(
        &self,
        provider: &AiProviderConfig,
        request: AiRequest,
        timeout: Duration,
    ) -> Result<String, AiError> {
        // Local Ollama stays on-machine; remote providers require explicit user consent.
        if !provider.kind.is_local() && !request.user_consented {
            return Err(AiError::ConsentRequired {
                provider: provider.name.clone(),
            });
        }

        let base = Self::effective_base(provider);
        let requires_tls = provider.kind.requires_api_key();
        let _ = validate_provider_base_url(&base, requires_tls)?;

        let user_content = if request.context.trim().is_empty() {
            request.prompt
        } else {
            format!("{}\n\nContext:\n{}", request.prompt, request.context)
        };

        let (url, body) = build_request_url_and_body(provider, &user_content);

        match provider.kind {
            AiProviderKind::OpenAi | AiProviderKind::OpenAiCompatible => {
                // OpenAI strictly requires an API key; custom OpenAI-compatible local servers may omit it.
                let api_key = if provider.kind == AiProviderKind::OpenAi {
                    Some(self.require_secret(provider)?)
                } else {
                    self.optional_secret(provider)?
                };
                let redact_key = api_key.as_deref().unwrap_or("");
                let mut req = self.http.post(url).timeout(timeout).json(&body);
                if let Some(key) = &api_key {
                    req = req.bearer_auth(key);
                }
                let resp = req
                    .send()
                    .await
                    .map_err(|e| AiError::Network(redact_secret(&e.to_string(), redact_key)))?;
                let status = resp.status();
                let text = resp
                    .text()
                    .await
                    .map_err(|e| AiError::Network(redact_secret(&e.to_string(), redact_key)))?;
                if !status.is_success() {
                    return Err(AiError::HttpStatus {
                        provider: provider.name.clone(),
                        status: status.as_u16(),
                        body: redact_secret(&text, redact_key),
                    });
                }
                let val: Value = serde_json::from_str(&text)
                    .map_err(|e| AiError::InvalidResponse(e.to_string()))?;
                val["choices"][0]["message"]["content"]
                    .as_str()
                    .map(ToString::to_string)
                    .ok_or_else(|| {
                        AiError::InvalidResponse("missing choices[0].message.content".to_string())
                    })
            }
            AiProviderKind::Gemini => {
                let api_key = self.require_secret(provider)?;
                let resp = self
                    .http
                    .post(url)
                    .timeout(timeout)
                    .header("x-goog-api-key", &api_key)
                    .json(&body)
                    .send()
                    .await
                    .map_err(|e| AiError::Network(redact_secret(&e.to_string(), &api_key)))?;
                let status = resp.status();
                let text = resp
                    .text()
                    .await
                    .map_err(|e| AiError::Network(redact_secret(&e.to_string(), &api_key)))?;
                if !status.is_success() {
                    return Err(AiError::HttpStatus {
                        provider: provider.name.clone(),
                        status: status.as_u16(),
                        body: redact_secret(&text, &api_key),
                    });
                }
                let val: Value = serde_json::from_str(&text)
                    .map_err(|e| AiError::InvalidResponse(e.to_string()))?;
                val["candidates"][0]["content"]["parts"][0]["text"]
                    .as_str()
                    .map(ToString::to_string)
                    .ok_or_else(|| {
                        AiError::InvalidResponse("missing Gemini candidate text".to_string())
                    })
            }
            AiProviderKind::Anthropic => {
                let api_key = self.require_secret(provider)?;
                let resp = self
                    .http
                    .post(url)
                    .timeout(timeout)
                    .header("x-api-key", &api_key)
                    .header("anthropic-version", "2023-06-01")
                    .json(&body)
                    .send()
                    .await
                    .map_err(|e| AiError::Network(redact_secret(&e.to_string(), &api_key)))?;
                let status = resp.status();
                let text = resp
                    .text()
                    .await
                    .map_err(|e| AiError::Network(redact_secret(&e.to_string(), &api_key)))?;
                if !status.is_success() {
                    return Err(AiError::HttpStatus {
                        provider: provider.name.clone(),
                        status: status.as_u16(),
                        body: redact_secret(&text, &api_key),
                    });
                }
                let val: Value = serde_json::from_str(&text)
                    .map_err(|e| AiError::InvalidResponse(e.to_string()))?;
                val["content"][0]["text"]
                    .as_str()
                    .map(ToString::to_string)
                    .ok_or_else(|| {
                        AiError::InvalidResponse("missing Anthropic content[0].text".to_string())
                    })
            }
            AiProviderKind::Ollama => {
                let resp = self
                    .http
                    .post(url)
                    .timeout(timeout)
                    .json(&body)
                    .send()
                    .await
                    .map_err(|e| AiError::Network(e.to_string()))?;
                let status = resp.status();
                let text = resp
                    .text()
                    .await
                    .map_err(|e| AiError::Network(e.to_string()))?;
                if !status.is_success() {
                    return Err(AiError::HttpStatus {
                        provider: provider.name.clone(),
                        status: status.as_u16(),
                        body: text,
                    });
                }
                let val: Value = serde_json::from_str(&text)
                    .map_err(|e| AiError::InvalidResponse(e.to_string()))?;
                val["message"]["content"]
                    .as_str()
                    .map(ToString::to_string)
                    .ok_or_else(|| {
                        AiError::InvalidResponse("missing Ollama message.content".to_string())
                    })
            }
        }
    }

    async fn test_connection(
        &self,
        provider: &AiProviderConfig,
        timeout: Duration,
    ) -> Result<String, AiError> {
        let models = self.list_models(provider, None, timeout).await?;
        let chat_count = models.iter().filter(|m| m.is_chat_capable).count();
        Ok(format!(
            "Connected to {} ({} model(s), {} chat-ready).",
            provider.name,
            models.len(),
            chat_count
        ))
    }

    async fn list_models(
        &self,
        provider: &AiProviderConfig,
        transient_api_key: Option<&str>,
        timeout: Duration,
    ) -> Result<Vec<AiModelInfo>, AiError> {
        let api_key = self.resolve_key(provider, transient_api_key)?;
        let base = validate_provider_base_url(&Self::effective_base(provider), api_key.is_some())?;
        let url = match provider.kind {
            AiProviderKind::OpenAi | AiProviderKind::OpenAiCompatible => {
                format!("{base}/v1/models")
            }
            AiProviderKind::Anthropic => format!("{base}/v1/models?limit=100"),
            AiProviderKind::Gemini => format!("{base}/v1beta/models?pageSize=100"),
            AiProviderKind::Ollama => format!("{base}/api/tags"),
        };
        let val = self
            .execute_json_get(
                &provider.name,
                url,
                provider.kind,
                api_key.as_deref(),
                timeout,
            )
            .await?;
        Ok(parse_models_response(provider.kind, &val))
    }

    async fn list_ollama_models(
        &self,
        base_url: &str,
        timeout: Duration,
    ) -> Result<Vec<String>, AiError> {
        let cfg = AiProviderConfig {
            id: uuid::Uuid::nil(),
            name: "Ollama".to_string(),
            kind: AiProviderKind::Ollama,
            base_url: (!base_url.trim().is_empty()).then(|| base_url.trim().to_string()),
            default_model: AiProviderKind::Ollama.default_model().to_string(),
            secret_ref: AiProviderKind::Ollama.default_secret_ref().to_string(),
            enabled: true,
        };
        Ok(self
            .list_models(&cfg, None, timeout)
            .await?
            .into_iter()
            .map(|m| m.id)
            .collect())
    }
}

/// Parse provider `/models` or Ollama `/api/tags` JSON into uniform sorted [`AiModelInfo`] records.
pub fn parse_models_response(kind: AiProviderKind, val: &Value) -> Vec<AiModelInfo> {
    let mut models: Vec<AiModelInfo> = match kind {
        AiProviderKind::OpenAi | AiProviderKind::OpenAiCompatible => val["data"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|item| {
                        let id = item["id"].as_str()?.trim().to_string();
                        if id.is_empty() {
                            return None;
                        }
                        let lower = id.to_ascii_lowercase();
                        let non_chat = [
                            "embedding",
                            "whisper",
                            "tts",
                            "dall-e",
                            "moderation",
                            "babbage",
                            "davinci",
                            "transcribe",
                            "realtime",
                            "sora",
                            "audio",
                        ]
                        .iter()
                        .any(|kw| lower.contains(kw))
                            || lower.contains("gpt-image");
                        Some(AiModelInfo {
                            id,
                            display_name: None,
                            owned_by: item["owned_by"].as_str().map(ToString::to_string),
                            is_chat_capable: !non_chat,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default(),
        AiProviderKind::Anthropic => val["data"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|item| {
                        let id = item["id"].as_str()?.trim().to_string();
                        if id.is_empty() {
                            return None;
                        }
                        Some(AiModelInfo {
                            id,
                            display_name: item["display_name"].as_str().map(ToString::to_string),
                            owned_by: Some("anthropic".to_string()),
                            is_chat_capable: true,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default(),
        AiProviderKind::Gemini => val["models"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|item| {
                        let raw = item["name"].as_str()?;
                        let id = normalize_gemini_model_id(raw).to_string();
                        if id.is_empty() {
                            return None;
                        }
                        let methods = item["supportedGenerationMethods"].as_array();
                        let is_chat_capable = methods.is_none_or(|m| {
                            m.iter().any(|v| v.as_str() == Some("generateContent"))
                        });
                        Some(AiModelInfo {
                            id,
                            display_name: item["displayName"].as_str().map(ToString::to_string),
                            owned_by: Some("google".to_string()),
                            is_chat_capable,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default(),
        AiProviderKind::Ollama => val["models"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|item| {
                        let id = item["name"].as_str()?.trim().to_string();
                        if id.is_empty() {
                            return None;
                        }
                        let owned_by = item["details"]["parameter_size"]
                            .as_str()
                            .map(ToString::to_string)
                            .or_else(|| {
                                item["details"]["family"].as_str().map(ToString::to_string)
                            });
                        Some(AiModelInfo {
                            id,
                            display_name: None,
                            owned_by,
                            is_chat_capable: true,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default(),
    };

    models.sort_by(|a, b| {
        b.is_chat_capable
            .cmp(&a.is_chat_capable)
            .then_with(|| a.id.cmp(&b.id))
    });
    models.dedup_by(|a, b| a.id == b.id);
    models
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::*;
    use droidforge_persistence::InMemorySecretStore;
    use uuid::Uuid;

    fn sample_cfg(kind: AiProviderKind, base_url: Option<&str>, model: &str) -> AiProviderConfig {
        AiProviderConfig {
            id: Uuid::new_v4(),
            name: kind.label().to_string(),
            kind,
            base_url: base_url.map(ToString::to_string),
            default_model: model.to_string(),
            secret_ref: kind.default_secret_ref().to_string(),
            enabled: true,
        }
    }

    #[test]
    fn redacts_api_keys_in_errors() {
        let secret = "sk-test-1234567890";
        let input = "auth failed for sk-test-1234567890 at endpoint";
        assert_eq!(
            redact_secret(input, secret),
            "auth failed for [REDACTED] at endpoint"
        );
    }

    #[test]
    fn skips_redaction_for_very_short_secrets() {
        assert_eq!(redact_secret("abc 123", "abc"), "abc 123");
    }

    #[test]
    fn builds_provider_specific_urls_and_payloads() {
        let (oai_url, oai_body) = build_request_url_and_body(
            &sample_cfg(AiProviderKind::OpenAi, None, "gpt-4o-mini"),
            "hi",
        );
        assert_eq!(oai_url, "https://api.openai.com/v1/chat/completions");
        assert_eq!(oai_body["model"], "gpt-4o-mini");

        let (ant_url, ant_body) = build_request_url_and_body(
            &sample_cfg(AiProviderKind::Anthropic, None, "claude-3-5-sonnet-latest"),
            "hi",
        );
        assert_eq!(ant_url, "https://api.anthropic.com/v1/messages");
        assert_eq!(ant_body["max_tokens"], 1024);

        let (gem_url, gem_body) = build_request_url_and_body(
            &sample_cfg(AiProviderKind::Gemini, None, "gemini-2.5-flash"),
            "hi",
        );
        assert_eq!(
            gem_url,
            "https://generativelanguage.googleapis.com/v1beta/models/gemini-2.5-flash:generateContent"
        );
        assert_eq!(gem_body["contents"][0]["parts"][0]["text"], "hi");

        let (oll_url, oll_body) =
            build_request_url_and_body(&sample_cfg(AiProviderKind::Ollama, None, "llama3.2"), "hi");
        assert_eq!(oll_url, "http://localhost:11434/api/chat");
        assert_eq!(oll_body["stream"], false);

        let (cus_url, _) = build_request_url_and_body(
            &sample_cfg(
                AiProviderKind::OpenAiCompatible,
                Some("https://my-proxy.example.com/"),
                "qwen",
            ),
            "hi",
        );
        assert_eq!(cus_url, "https://my-proxy.example.com/v1/chat/completions");
    }

    #[tokio::test]
    async fn blocks_remote_provider_without_explicit_consent() {
        let store = Arc::new(InMemorySecretStore::new());
        let client = HttpAiClient::new(store).expect("client build");
        let cfg = sample_cfg(AiProviderKind::Gemini, None, "gemini-2.5-flash");
        let req = AiRequest {
            prompt: "explain error".to_string(),
            context: "NullPointerException".to_string(),
            user_consented: false,
        };
        let err = client
            .explain(&cfg, req)
            .await
            .expect_err("must require consent");
        assert!(matches!(err, AiError::ConsentRequired { .. }));
    }

    #[tokio::test]
    async fn fails_cleanly_when_api_key_is_missing() {
        let store = Arc::new(InMemorySecretStore::new());
        let client = HttpAiClient::new(store).expect("client build");
        let cfg = sample_cfg(AiProviderKind::OpenAi, None, "gpt-4o-mini");
        let req = AiRequest {
            prompt: "explain error".to_string(),
            context: String::new(),
            user_consented: true,
        };
        let err = client
            .explain(&cfg, req)
            .await
            .expect_err("must report missing key");
        assert!(matches!(err, AiError::MissingApiKey(_)));
    }

    #[test]
    fn normalizes_gemini_model_prefix() {
        assert_eq!(
            normalize_gemini_model_id("models/gemini-2.5-flash"),
            "gemini-2.5-flash"
        );
        let (gem_url, _) = build_request_url_and_body(
            &sample_cfg(AiProviderKind::Gemini, None, "models/gemini-2.5-pro"),
            "hi",
        );
        assert_eq!(
            gem_url,
            "https://generativelanguage.googleapis.com/v1beta/models/gemini-2.5-pro:generateContent"
        );
    }

    #[test]
    fn validates_transport_security_on_provider_urls() {
        assert!(validate_provider_base_url("http://localhost:11434", true).is_ok());
        assert!(validate_provider_base_url("http://127.0.0.1:8000/", true).is_ok());
        assert!(validate_provider_base_url("https://api.openai.com/", true).is_ok());
        assert!(matches!(
            validate_provider_base_url("http://api.openai.com", true),
            Err(AiError::InvalidUrl(_))
        ));
        assert!(matches!(
            validate_provider_base_url("file:///etc/passwd", false),
            Err(AiError::InvalidUrl(_))
        ));
    }

    #[test]
    fn parses_live_models_for_all_providers() {
        let oai = serde_json::json!({
            "data": [
                {"id": "text-embedding-3-small", "owned_by": "openai"},
                {"id": "gpt-4o", "owned_by": "openai"},
                {"id": "gpt-4o-mini", "owned_by": "system"}
            ]
        });
        let parsed_oai = parse_models_response(AiProviderKind::OpenAi, &oai);
        assert_eq!(parsed_oai[0].id, "gpt-4o");
        assert!(parsed_oai[0].is_chat_capable);
        assert!(!parsed_oai[2].is_chat_capable);

        let gem = serde_json::json!({
            "models": [
                {
                    "name": "models/embedding-001",
                    "displayName": "Embedding 001",
                    "supportedGenerationMethods": ["embedContent"]
                },
                {
                    "name": "models/gemini-2.5-flash",
                    "displayName": "Gemini 2.5 Flash",
                    "supportedGenerationMethods": ["generateContent", "countTokens"]
                }
            ]
        });
        let parsed_gem = parse_models_response(AiProviderKind::Gemini, &gem);
        assert_eq!(parsed_gem[0].id, "gemini-2.5-flash");
        assert!(parsed_gem[0].is_chat_capable);
        assert_eq!(parsed_gem[1].id, "embedding-001");
        assert!(!parsed_gem[1].is_chat_capable);

        let ant = serde_json::json!({
            "data": [
                {"id": "claude-3-7-sonnet-latest", "display_name": "Claude 3.7 Sonnet"}
            ]
        });
        let parsed_ant = parse_models_response(AiProviderKind::Anthropic, &ant);
        assert_eq!(parsed_ant.len(), 1);
        assert_eq!(
            parsed_ant[0].display_name.as_deref(),
            Some("Claude 3.7 Sonnet")
        );

        let oll = serde_json::json!({
            "models": [
                {"name": "qwen2.5-coder:7b", "details": {"parameter_size": "7.6B"}}
            ]
        });
        let parsed_oll = parse_models_response(AiProviderKind::Ollama, &oll);
        assert_eq!(parsed_oll[0].id, "qwen2.5-coder:7b");
        assert_eq!(parsed_oll[0].owned_by.as_deref(), Some("7.6B"));
    }
}
