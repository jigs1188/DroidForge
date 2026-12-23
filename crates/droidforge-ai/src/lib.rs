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
use droidforge_domain::{AiProviderConfig, AiProviderKind};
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
    #[error("invalid response format from provider: {0}")]
    InvalidResponse(String),
    #[error("secret store error: {0}")]
    SecretStore(#[from] droidforge_persistence::PersistenceError),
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
                provider.default_model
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

    fn effective_base(provider: &AiProviderConfig) -> String {
        provider
            .base_url
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| provider.kind.default_base_url())
            .trim_end_matches('/')
            .to_string()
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
        let base = Self::effective_base(provider);
        match provider.kind {
            AiProviderKind::Ollama => {
                let models = self.list_ollama_models(&base, timeout).await?;
                Ok(format!(
                    "Connected to Ollama ({} model(s) installed).",
                    models.len()
                ))
            }
            AiProviderKind::OpenAi | AiProviderKind::OpenAiCompatible => {
                let api_key = if provider.kind == AiProviderKind::OpenAi {
                    Some(self.require_secret(provider)?)
                } else {
                    self.optional_secret(provider)?
                };
                let redact_key = api_key.as_deref().unwrap_or("");
                let url = format!("{base}/v1/models");
                let mut req = self.http.get(url).timeout(timeout);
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
                Ok(format!(
                    "Connected to {} (HTTP {}).",
                    provider.name,
                    status.as_u16()
                ))
            }
            AiProviderKind::Anthropic => {
                let api_key = self.require_secret(provider)?;
                let url = format!("{base}/v1/models");
                let resp = self
                    .http
                    .get(url)
                    .timeout(timeout)
                    .header("x-api-key", &api_key)
                    .header("anthropic-version", "2023-06-01")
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
                Ok(format!(
                    "Connected to Anthropic (HTTP {}).",
                    status.as_u16()
                ))
            }
            AiProviderKind::Gemini => {
                let api_key = self.require_secret(provider)?;
                let url = format!("{base}/v1beta/models");
                let resp = self
                    .http
                    .get(url)
                    .timeout(timeout)
                    .header("x-goog-api-key", &api_key)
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
                Ok(format!(
                    "Connected to Google Gemini (HTTP {}).",
                    status.as_u16()
                ))
            }
        }
    }

    async fn list_ollama_models(
        &self,
        base_url: &str,
        timeout: Duration,
    ) -> Result<Vec<String>, AiError> {
        let base = if base_url.trim().is_empty() {
            AiProviderKind::Ollama.default_base_url()
        } else {
            base_url.trim()
        }
        .trim_end_matches('/');
        let url = format!("{base}/api/tags");
        let resp = self
            .http
            .get(url)
            .timeout(timeout)
            .send()
            .await
            .map_err(|e| AiError::Network(format!("Ollama unreachable at {base}: {e}")))?;
        let status = resp.status();
        let text = resp
            .text()
            .await
            .map_err(|e| AiError::Network(e.to_string()))?;
        if !status.is_success() {
            return Err(AiError::HttpStatus {
                provider: "Ollama".to_string(),
                status: status.as_u16(),
                body: text,
            });
        }
        let val: Value =
            serde_json::from_str(&text).map_err(|e| AiError::InvalidResponse(e.to_string()))?;
        let models = val["models"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|m| m["name"].as_str().map(ToString::to_string))
                    .collect()
            })
            .unwrap_or_default();
        Ok(models)
    }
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
}
