//! Throttled bridge from `folderpilot_core::events::ProgressSink` to Tauri events.

use folderpilot_core::events::{ProgressEvent, ProgressSink};
use std::{
    sync::Mutex,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter};

/// Event channel name for background job progress updates.
pub const EVENT_JOB_PROGRESS: &str = "fp://job-progress";
/// Event channel name for background job completion.
pub const EVENT_JOB_COMPLETED: &str = "fp://job-completed";
/// Event channel name for background job fatal failure.
pub const EVENT_JOB_FAILED: &str = "fp://job-failed";
/// Event channel name emitted when external AI is automatically disabled after an API failure.
pub const EVENT_AI_DISABLED: &str = "fp://ai-disabled";

const THROTTLE_INTERVAL: Duration = Duration::from_millis(100);
const MIN_PERCENT_DELTA: f32 = 1.0;

#[derive(Default)]
struct ThrottleState {
    last_emit: Option<Instant>,
    last_percent: f32,
}

/// Emits core [`ProgressEvent`] updates to the frontend at most every 100 ms or 1%.
pub struct ThrottledTauriEmitter {
    app: AppHandle,
    state: Mutex<ThrottleState>,
}

impl ThrottledTauriEmitter {
    /// Wraps a Tauri [`AppHandle`] for throttled progress delivery.
    #[must_use]
    pub fn new(app: AppHandle) -> Self {
        Self {
            app,
            state: Mutex::new(ThrottleState::default()),
        }
    }
}

impl ProgressSink for ThrottledTauriEmitter {
    fn on_progress(&self, event: ProgressEvent) {
        let is_terminal =
            event.percent >= 100.0 || (event.total > 0 && event.current >= event.total);
        let should_emit = match self.state.lock() {
            Ok(mut guard) => {
                let now = Instant::now();
                let time_elapsed = guard
                    .last_emit
                    .is_none_or(|prev| now.duration_since(prev) >= THROTTLE_INTERVAL);
                let percent_jumped =
                    (event.percent - guard.last_percent).abs() >= MIN_PERCENT_DELTA;

                if is_terminal || time_elapsed || percent_jumped {
                    guard.last_emit = Some(now);
                    guard.last_percent = event.percent;
                    true
                } else {
                    false
                }
            }
            Err(_) => false,
        };

        if should_emit {
            let _ = self.app.emit(EVENT_JOB_PROGRESS, &event);
        }
    }
}
