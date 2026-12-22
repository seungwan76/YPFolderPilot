//! Optional Google Gemini API adapter using the current Interactions REST API
//! (`POST /v1beta/interactions`, `Api-Revision: 2026-05-20`).
//!
//! API credentials are loaded exclusively from `.env` / process environment (`GEMINI_API_KEY`)
//! and are NEVER exposed to the React frontend or logged.

use folderpilot_core::{
    classifier::{AiClassificationContext, AiClassificationHint, AiClassifierProvider},
    error::CoreError,
};
use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{path::PathBuf, time::Duration};
use tracing::warn;

/// Current default Gemini model for fast structured classification.
pub const DEFAULT_GEMINI_MODEL: &str = "gemini-3.8-flash";
const INTERACTIONS_ENDPOINT: &str = "https://generativelanguage.googleapis.com/v1beta/interactions";
const API_REVISION: &str = "2026-05-20";
const PLACEHOLDER_KEY: &str = "MY_GEMINI_API_KEY";
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(45);
const RETRY_BACKOFF: Duration = Duration::from_millis(1200);
const MAX_ATTEMPTS: usize = 2;
const MAX_ITEMS_PER_BATCH: usize = 40;

/// Safe status metadata sent to the frontend (never contains the secret key).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiProviderStatus {
    /// Provider display label.
    pub provider: String,
    /// Active Gemini model ID (`GEMINI_MODEL` or default `gemini-3.8-flash`).
    pub model: String,
    /// True only when a non-empty, non-placeholder `GEMINI_API_KEY` is present.
    pub key_configured: bool,
    /// True when `.env` still holds the `.env.example` placeholder value.
    pub is_placeholder: bool,
    /// Optional location where `.env` was found.
    pub env_file_found: bool,
}

/// Loads `.env` from current working directory or beside the executable (non-fatal if absent).
pub fn load_dotenv_quietly() -> bool {
    if dotenvy::dotenv().is_ok() {
        return true;
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let beside_exe: PathBuf = dir.join(".env");
        if beside_exe.exists() && dotenvy::from_path(beside_exe).is_ok() {
            return true;
        }
    }
    false
}

/// Evaluates whether `GEMINI_API_KEY` is validly configured without revealing its value.
#[must_use]
pub fn read_gemini_status(env_file_found: bool) -> AiProviderStatus {
    let raw_key = std::env::var("GEMINI_API_KEY").ok();
    let model = std::env::var("GEMINI_MODEL")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| DEFAULT_GEMINI_MODEL.to_string());

    let (key_configured, is_placeholder) = classify_api_key(raw_key.as_deref());
    AiProviderStatus {
        provider: "Google Gemini".to_string(),
        model,
        key_configured,
        is_placeholder,
        env_file_found,
    }
}

fn classify_api_key(raw: Option<&str>) -> (bool, bool) {
    let Some(val) = raw.map(str::trim) else {
        return (false, false);
    };
    if val.is_empty() {
        return (false, false);
    }
    if val == PLACEHOLDER_KEY || val.starts_with("MY_") {
        return (false, true);
    }
    (true, false)
}

/// Optional Gemini provider implementing `folderpilot-core`'s [`AiClassifierProvider`].
pub struct GeminiAiProvider {
    api_key: String,
    model: String,
    client: Client,
    custom_rules_md: Option<String>,
}

impl GeminiAiProvider {
    /// Builds a [`GeminiAiProvider`] from environment variables loaded from `.env`.
    ///
    /// Returns `Ok(None)` cleanly if `GEMINI_API_KEY` is missing or still a placeholder.
    ///
    /// # Errors
    /// Returns [`CoreError::Classification`] only if the HTTP client fails to initialize.
    pub fn from_env() -> Result<Option<Self>, CoreError> {
        let raw_key = std::env::var("GEMINI_API_KEY").ok();
        let (configured, is_placeholder) = classify_api_key(raw_key.as_deref());
        if !configured {
            if is_placeholder {
                warn!("GEMINI_API_KEY is still a placeholder; skipping external AI classification");
            }
            return Ok(None);
        }

        let api_key = raw_key.map(|k| k.trim().to_string()).unwrap_or_default();
        let model = std::env::var("GEMINI_MODEL")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| DEFAULT_GEMINI_MODEL.to_string());

        let client = Client::builder()
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(REQUEST_TIMEOUT)
            .build()
            .map_err(|e| CoreError::Classification {
                reason: format!("failed to initialize HTTP client: {e}"),
            })?;

        Ok(Some(Self {
            api_key,
            model,
            client,
            custom_rules_md: None,
        }))
    }

    /// Attaches optional user-defined Markdown organization rules (safely capped at 10,000 chars)
    /// so Gemini follows the user's custom grouping preferences (including full `pilot_rules.md`).
    #[must_use]
    pub fn with_custom_rules_md(mut self, md: Option<String>) -> Self {
        self.custom_rules_md = md.map(|s| s.chars().take(10_000).collect());
        self
    }
}

#[derive(Debug, Deserialize)]
struct GeminiBatchResponse {
    #[serde(default)]
    suggestions: Vec<GeminiSuggestion>,
}

#[derive(Debug, Deserialize)]
struct GeminiSuggestion {
    file_meta_id: String,
    topic_key: String,
    topic_label: String,
    confidence: f64,
}

impl AiClassifierProvider for GeminiAiProvider {
    fn id(&self) -> &str {
        "gemini"
    }

    fn requires_network(&self) -> bool {
        true
    }

    fn classify_batch(
        &self,
        items: &[AiClassificationContext],
    ) -> Result<Vec<AiClassificationHint>, CoreError> {
        if items.is_empty() {
            return Ok(Vec::new());
        }

        let limited: Vec<Value> = items
            .iter()
            .take(MAX_ITEMS_PER_BATCH)
            .map(|item| {
                json!({
                    "file_meta_id": item.file_meta_id,
                    "name": item.name,
                    "keywords": item.keywords.iter().take(12).collect::<Vec<_>>(),
                })
            })
            .collect();

        let custom_rules_block = self
            .custom_rules_md
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(|s| {
                format!(
                    "\nUSER CUSTOM ORGANIZATION RULES (highest priority — ALWAYS format Johnny.Decimal \
                     folder names as `NN. Name`, e.g. `20. Areas/21. Finance_Tax`, NOT `20_Areas`. \
                     Every organized folder MUST have a Johnny.Decimal prefix; if none applies, \
                     use the rule file's `unnumbered_fallback_folder`/`fallback_folder` \
                     (default `30. Resources/99. Etc` only when unspecified)):\n{s}\n"
                )
            })
            .unwrap_or_default();

        let prompt = format!(
            "Classify these local file/folder entries by their PRIMARY PURPOSE into a small, \
             cohesive set of reusable folder topics. \
             CRITICAL RULES:\n\
             1. Group files created for the same purpose into ONE shared topic folder.\n\
             2. Reuse these standard topic_key values whenever applicable: \
                careers_resumes (Resumes & Careers / 이력서 및 경력), \
                admin_certificates (Certificates & Admin / 증명서 및 행정), \
                hr_work_admin (HR & Work Admin / 인사 및 업무), \
                personal_health (Health & Medical / 건강 및 의료), \
                travel_lifestyle (Travel & Lifestyle / 여행 및 생활), \
                real_estate_housing (Real Estate & Housing / 부동산 및 주거), \
                presentations_pitch (Presentations / 발표 및 슬라이드), \
                product_project (Projects & Planning / 프로젝트 및 기획), \
                sales_marketing (Sales & Marketing / 영업 및 마케팅), \
                reports_proposals (Reports / 보고서 및 기획), \
                meetings_notes (Meetings & Notes / 회의록 및 메모), \
                finance_accounting (Finance & Accounting / 재무 및 회계), \
                legal_contracts (Legal & Contracts / 계약 및 법무), \
                manuals_guides (Manuals & Guides / 매뉴얼 및 가이드), \
                education_study (Education & Study / 교육 및 학습), \
                media_design (Design & Media / 디자인 및 미디어), \
                software_installers (Installers & Apps / 설치 파일 및 프로그램), \
                archives_backups (Archives & Backups / 압축 및 백업), \
                embedded_linux (Embedded Linux / 임베디드 리눅스), \
                hardware_design (Hardware Design / 하드웨어 설계), \
                firmware_mcu (Firmware & MCU / 펌웨어 및 MCU), \
                software_development (Software Development / 소프트웨어 개발), \
                data_analytics (Data & Analytics / 데이터 및 분석).\n\
             3. Do NOT split files into separate folders by company name, person name, or date \
                (for example, resumes for Samsung and Hyundai MUST both use 'careers_resumes').\n\
             4. Group technical standards sharing the same leading format code together \
                (for example, all IEEE* files together as 'std_ieee' / 'IEEE', and all KEPIC \
                ENB/END/ENE files together as 'std_kepic' / 'KEPIC').\n\
             5. Only filenames and short keywords are provided. Return JSON matching the schema \
                with confidence between 0.0 and 1.0.\n{custom_rules_block}{}",
            serde_json::to_string(&limited).unwrap_or_else(|_| "[]".to_string())
        );

        let body = build_classify_request_body(&self.model, &prompt);
        let raw_json = self.send_with_retry(&body)?;

        let text =
            extract_interaction_text(&raw_json).ok_or_else(|| CoreError::Classification {
                reason: "Gemini response did not contain a text step".to_string(),
            })?;

        let parsed: GeminiBatchResponse =
            serde_json::from_str(&text).map_err(|e| CoreError::Classification {
                reason: format!("failed to parse Gemini structured suggestions: {e}"),
            })?;

        Ok(parsed
            .suggestions
            .into_iter()
            .filter(|s| !s.topic_key.trim().is_empty() && !s.topic_label.trim().is_empty())
            .map(|s| AiClassificationHint {
                file_meta_id: s.file_meta_id,
                topic_key: s.topic_key.trim().to_lowercase(),
                topic_label: s.topic_label.trim().to_string(),
                confidence: s.confidence.clamp(0.0, 1.0),
            })
            .collect())
    }

    fn suggest_topic_name(&self, _cluster_terms: &[String]) -> Result<Option<String>, CoreError> {
        Ok(None)
    }
}

impl GeminiAiProvider {
    fn send_with_retry(&self, body: &Value) -> Result<Value, CoreError> {
        let mut last_err = None;
        for attempt in 1..=MAX_ATTEMPTS {
            let result = self
                .client
                .post(INTERACTIONS_ENDPOINT)
                .header("x-goog-api-key", &self.api_key)
                .header("Content-Type", "application/json")
                .header("Api-Revision", API_REVISION)
                .json(body)
                .send();

            match result {
                Ok(resp) => {
                    let status = resp.status();
                    if status.is_success() {
                        return resp.json().map_err(|e| CoreError::Classification {
                            reason: format!("failed to decode Gemini response JSON: {e}"),
                        });
                    }
                    let code = status.as_u16();
                    let retryable = matches!(code, 429 | 500 | 502 | 503 | 504);
                    let detail = format!("Gemini API returned HTTP {code} (model={})", self.model);
                    if retryable && attempt < MAX_ATTEMPTS {
                        warn!(attempt, status = code, model = %self.model, "transient Gemini HTTP error; retrying");
                        last_err = Some(CoreError::Classification { reason: detail });
                        std::thread::sleep(RETRY_BACKOFF);
                        continue;
                    }
                    return Err(CoreError::Classification { reason: detail });
                }
                Err(e) => {
                    let retryable = e.is_timeout() || e.is_connect() || e.is_request();
                    let detail = format_reqwest_error(&e, &self.model);
                    if retryable && attempt < MAX_ATTEMPTS {
                        warn!(attempt, model = %self.model, error = %detail, "transient Gemini transport error; retrying");
                        last_err = Some(CoreError::Classification { reason: detail });
                        std::thread::sleep(RETRY_BACKOFF);
                        continue;
                    }
                    return Err(CoreError::Classification { reason: detail });
                }
            }
        }
        Err(last_err.unwrap_or_else(|| CoreError::Classification {
            reason: "Gemini API request failed after retry".to_string(),
        }))
    }
}

fn format_reqwest_error(err: &reqwest::Error, model: &str) -> String {
    let kind = if err.is_timeout() {
        "timeout"
    } else if err.is_connect() {
        "connect"
    } else {
        "request"
    };
    let mut chain = err.to_string();
    let mut source = std::error::Error::source(err);
    while let Some(cause) = source {
        chain.push_str(" -> ");
        chain.push_str(&cause.to_string());
        source = cause.source();
    }
    format!("Gemini API {kind} error (model={model}): {chain}")
}

/// Constructs a Gemini Interactions API v1beta request payload with structured JSON output.
fn build_classify_request_body(model: &str, prompt: &str) -> Value {
    json!({
        "model": model,
        "input": prompt,
        "generation_config": {
            "thinking_level": "low"
        },
        "response_format": {
            "type": "text",
            "mime_type": "application/json",
            "schema": {
                "type": "object",
                "properties": {
                    "suggestions": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "properties": {
                                "file_meta_id": { "type": "string" },
                                "topic_key": { "type": "string" },
                                "topic_label": { "type": "string" },
                                "confidence": { "type": "number" }
                            },
                            "required": ["file_meta_id", "topic_key", "topic_label", "confidence"]
                        }
                    }
                },
                "required": ["suggestions"]
            }
        }
    })
}

/// Extracts generated text from the current Interactions API `steps` array
/// (falling back cleanly to `output_text` if present).
fn extract_interaction_text(raw: &Value) -> Option<String> {
    if let Some(steps) = raw.get("steps").and_then(Value::as_array) {
        for step in steps.iter().rev() {
            let is_model_output = step
                .get("type")
                .and_then(Value::as_str)
                .is_none_or(|t| t == "model_output");
            if is_model_output && let Some(contents) = step.get("content").and_then(Value::as_array)
            {
                for part in contents {
                    if let Some(text) = part.get("text").and_then(Value::as_str)
                        && !text.trim().is_empty()
                    {
                        return Some(text.to_string());
                    }
                }
            }
        }
    }

    raw.get("output_text")
        .and_then(Value::as_str)
        .map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholder_and_empty_keys_are_not_treated_as_configured() {
        assert_eq!(classify_api_key(None), (false, false));
        assert_eq!(classify_api_key(Some("   ")), (false, false));
        assert_eq!(classify_api_key(Some("MY_GEMINI_API_KEY")), (false, true));
        assert_eq!(
            classify_api_key(Some("AIzaSyRealExampleKey")),
            (true, false)
        );
    }

    #[test]
    fn request_body_matches_current_interactions_structured_schema() {
        let body = build_classify_request_body("gemini-3.8-flash", "classify");
        assert_eq!(body["model"], "gemini-3.8-flash");
        assert_eq!(body["generation_config"]["thinking_level"], "low");
        assert_eq!(body["response_format"]["type"], "text");
        assert_eq!(body["response_format"]["mime_type"], "application/json");
        assert!(body.get("response_mime_type").is_none());
    }

    #[test]
    #[ignore = "calls live Gemini API using .env GEMINI_API_KEY"]
    fn live_gemini_smoke_test() {
        let _ = load_dotenv_quietly();
        let provider = GeminiAiProvider::from_env()
            .unwrap_or_else(|e| panic!("from_env failed: {e}"))
            .unwrap_or_else(|| panic!("GEMINI_API_KEY not configured"));
        let sample = vec![AiClassificationContext {
            file_meta_id: "smoke_1".to_string(),
            name: "resume_samsung.pdf".to_string(),
            keywords: vec!["resume".to_string(), "이력서".to_string()],
        }];
        let hints = provider
            .classify_batch(&sample)
            .unwrap_or_else(|e| panic!("classify_batch failed: {e}"));
        assert!(!hints.is_empty(), "expected at least one hint");
    }

    #[test]
    fn extracts_text_from_interactions_steps_payload() {
        let sample = json!({
            "steps": [
                { "type": "user_input", "content": [{ "text": "prompt" }] },
                {
                    "type": "model_output",
                    "content": [{
                        "type": "text",
                        "text": "{\"suggestions\":[{\"file_meta_id\":\"f1\",\"topic_key\":\"embedded_linux\",\"topic_label\":\"Embedded Linux\",\"confidence\":0.88}]}"
                    }]
                }
            ]
        });

        let text = extract_interaction_text(&sample);
        assert!(text.is_some());
        if let Some(json_str) = text {
            let parsed: Result<GeminiBatchResponse, _> = serde_json::from_str(&json_str);
            assert!(parsed.is_ok());
            assert_eq!(parsed.ok().map(|p| p.suggestions.len()), Some(1));
        }
    }
}
