//! Shared desktop application state managed by Tauri.

use folderpilot_core::{cancel::CancelToken, storage::Database};
use std::{collections::HashMap, path::PathBuf, sync::Mutex};
use tracing_appender::non_blocking::WorkerGuard;

/// Application state shared across Tauri command invocations.
pub struct AppState {
    /// Serialized access to the local SQLite database.
    pub db: Mutex<Database>,
    /// Path to the local SQLite database file.
    pub db_path: PathBuf,
    /// Path to the local rolling log directory.
    pub log_dir: PathBuf,
    /// Whether a local `.env` file was discovered on startup.
    pub env_file_found: bool,
    /// Active background job cancellation tokens keyed by `job_id`.
    pub active_jobs: Mutex<HashMap<String, CancelToken>>,
    /// Keeps the non-blocking log writer flushed for the lifetime of the app.
    pub _log_guard: Option<WorkerGuard>,
}

impl AppState {
    /// Constructs a new [`AppState`] instance.
    #[must_use]
    pub fn new(
        db: Database,
        db_path: PathBuf,
        log_dir: PathBuf,
        env_file_found: bool,
        log_guard: Option<WorkerGuard>,
    ) -> Self {
        Self {
            db: Mutex::new(db),
            db_path,
            log_dir,
            env_file_found,
            active_jobs: Mutex::new(HashMap::new()),
            _log_guard: log_guard,
        }
    }
}
