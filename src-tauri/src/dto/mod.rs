//! IPC Data Transfer Objects (DTOs) and structured error mapping.

use folderpilot_core::error::CoreError;
use serde::{Deserialize, Serialize};

/// Structured error object returned to the React frontend over IPC.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IpcError {
    /// Stable machine-readable error code.
    pub code: String,
    /// User-facing summary message.
    pub message: String,
    /// Whether the operation can be retried or continued safely.
    pub recoverable: bool,
}

impl From<CoreError> for IpcError {
    fn from(err: CoreError) -> Self {
        Self {
            code: err.code().to_string(),
            message: err.to_string(),
            recoverable: !err.is_fatal(),
        }
    }
}

impl IpcError {
    /// Builds an internal lock/state error DTO.
    #[must_use]
    pub fn internal(message: impl Into<String>) -> Self {
        Self {
            code: "INTERNAL_ERROR".to_string(),
            message: message.into(),
            recoverable: false,
        }
    }
}

/// Connectivity check payload returned by `ping`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PingResultDto {
    /// Echoed message confirming round-trip IPC.
    pub reply: String,
    /// Core engine version.
    pub core_version: String,
}

/// Local runtime metadata displayed on the Dashboard and Settings screens.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfoDto {
    /// Application display name.
    pub app_name: String,
    /// Desktop shell version.
    pub app_version: String,
    /// Independent core library version.
    pub core_version: String,
    /// Current SQLite schema migration version.
    pub schema_version: i64,
    /// Local SQLite database file path.
    pub db_path: String,
    /// Local log directory path.
    pub log_dir: String,
    /// Whether the app is running fully offline with no external AI active.
    pub offline_mode: bool,
}

/// Completion event payload emitted when a background job finishes.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JobCompletedDto {
    /// Job identifier.
    pub job_id: String,
    /// Resulting entity ID when applicable (e.g. `session_id`).
    pub summary_id: Option<String>,
    /// True if stopped by user cancellation.
    pub cancelled: bool,
    /// Human-readable summary message.
    pub message: String,
}

/// Failure event payload emitted when a background job aborts fatally.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JobFailedDto {
    /// Job identifier.
    pub job_id: String,
    /// Stable error code.
    pub error_code: String,
    /// Human-readable failure reason.
    pub message: String,
    /// Whether retrying can recover cleanly.
    pub recoverable: bool,
}

/// Returned immediately when `start_scan` schedules a background scan job.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StartScanResultDto {
    /// Active background job ID for progress and cancellation.
    pub job_id: String,
}

/// Returned immediately when `start_analysis` schedules extraction, classification, and planning.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StartAnalysisResultDto {
    /// Active background job ID for progress and cancellation.
    pub job_id: String,
}

/// Emitted when external AI integration is automatically disabled after a connection/API failure.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiDisabledDto {
    /// Human-readable reason explaining why AI was disabled.
    pub reason: String,
}

/// Combined scan item + classification result displayed on `AnalysisPage`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalysisRowDto {
    /// Corresponding `file_metadata.id`.
    pub file_meta_id: String,
    /// Relative path under root.
    pub relative_path: String,
    /// Base file/folder name.
    pub name: String,
    /// Move-unit role label.
    pub move_unit_role: String,
    /// Extraction outcome status.
    pub extraction_status: String,
    /// Assigned topic key (`None` if unclassified).
    pub topic_key: Option<String>,
    /// Display topic label.
    pub topic_label: Option<String>,
    /// Confidence score (`0.0..=1.0`).
    pub confidence_score: f64,
    /// Confidence tier string (`HIGH`/`MEDIUM`/`LOW`/`UNCLASSIFIED`).
    pub confidence_tier: String,
    /// Classifier source label.
    pub classifier_source: String,
    /// Structured evidence payload.
    pub evidence: folderpilot_core::models::ClassificationEvidence,
}
