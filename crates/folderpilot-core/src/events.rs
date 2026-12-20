//! Progress reporting abstractions independent of any UI framework.

use serde::{Deserialize, Serialize};

/// High-level phase identifier emitted in progress events.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobPhase {
    /// Foundation/demo connectivity check.
    SystemCheck,
    /// Recursive directory scanning.
    Scanning,
    /// Document and source content extraction.
    Extracting,
    /// Local topic classification.
    Classifying,
    /// Topic grouping and organization plan generation.
    Planning,
    /// Approved file move execution.
    Organizing,
    /// Transaction rollback or undo.
    Undoing,
    /// Startup crash recovery inspection.
    Recovering,
}

/// Structured progress update emitted by background core operations.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgressEvent {
    /// Active job identifier.
    pub job_id: String,
    /// Current pipeline phase.
    pub phase: JobPhase,
    /// Completed item count in this phase.
    pub current: u64,
    /// Total item count in this phase (`0` when indeterminate).
    pub total: u64,
    /// Progress percentage (`0.0` ..= `100.0`).
    pub percent: f32,
    /// Human-readable status summary.
    pub message: String,
    /// Optional currently processed relative path/item name.
    pub current_item: Option<String>,
}

/// Sink trait implemented by CLI reporters, tests, or Tauri event bridges.
pub trait ProgressSink: Send + Sync {
    /// Receives a progress update from the core engine.
    fn on_progress(&self, event: ProgressEvent);
}

/// No-op progress sink used when progress reporting is not required.
#[derive(Debug, Default)]
pub struct NoopProgressSink;

impl ProgressSink for NoopProgressSink {
    fn on_progress(&self, _event: ProgressEvent) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noop_sink_accepts_events() {
        let sink = NoopProgressSink;
        sink.on_progress(ProgressEvent {
            job_id: "job_1".to_string(),
            phase: JobPhase::SystemCheck,
            current: 1,
            total: 1,
            percent: 100.0,
            message: "ok".to_string(),
            current_item: None,
        });
    }
}
