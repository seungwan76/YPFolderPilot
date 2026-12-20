//! Phase 1 system, settings, and IPC foundation commands.
//!
//! Commands intentionally contain no business logic: they validate inputs,
//! delegate to `folderpilot-core`, and return structured DTOs.

use crate::{
    dto::{AppInfoDto, IpcError, JobCompletedDto, PingResultDto},
    events::{EVENT_JOB_COMPLETED, ThrottledTauriEmitter},
    state::AppState,
};
use folderpilot_core::{
    APP_NAME, CORE_VERSION,
    cancel::CancelToken,
    config::AppSettings,
    events::{JobPhase, ProgressEvent, ProgressSink},
    storage::SettingsRepository,
};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};
use tracing::info;
use uuid::Uuid;

/// Verifies round-trip IPC between React frontend, Tauri shell, and `folderpilot-core`.
#[tauri::command]
pub fn ping(message: String) -> Result<PingResultDto, IpcError> {
    if message.len() > 256 {
        return Err(IpcError::internal("ping message exceeds 256 bytes"));
    }
    Ok(PingResultDto {
        reply: format!("pong: {message}"),
        core_version: CORE_VERSION.to_string(),
    })
}

/// Returns local application, core engine, and SQLite metadata.
#[tauri::command]
pub fn get_app_info(state: State<'_, AppState>) -> Result<AppInfoDto, IpcError> {
    let db = state
        .db
        .lock()
        .map_err(|_| IpcError::internal("database mutex poisoned"))?;
    let schema_version = db.schema_version().map_err(IpcError::from)?;

    Ok(AppInfoDto {
        app_name: APP_NAME.to_string(),
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        core_version: CORE_VERSION.to_string(),
        schema_version,
        db_path: state.db_path.display().to_string(),
        log_dir: state.log_dir.display().to_string(),
        offline_mode: true,
    })
}

/// Loads persisted application settings from SQLite.
#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Result<AppSettings, IpcError> {
    let db = state
        .db
        .lock()
        .map_err(|_| IpcError::internal("database mutex poisoned"))?;
    let repo = SettingsRepository::new(&db);
    repo.load().map_err(IpcError::from)
}

/// Validates and persists updated application settings in SQLite.
#[tauri::command]
pub fn update_settings(
    settings: AppSettings,
    state: State<'_, AppState>,
) -> Result<AppSettings, IpcError> {
    let db = state
        .db
        .lock()
        .map_err(|_| IpcError::internal("database mutex poisoned"))?;
    let repo = SettingsRepository::new(&db);
    repo.save(&settings).map_err(IpcError::from)?;
    info!("updated persisted application settings");
    Ok(settings)
}

/// Starts a cancellable background progress check verifying Tokio + Event throttling.
#[tauri::command]
pub fn run_foundation_check(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<String, IpcError> {
    let job_id = format!("job_{}", Uuid::now_v7());
    let token = CancelToken::new();

    {
        let mut jobs = state
            .active_jobs
            .lock()
            .map_err(|_| IpcError::internal("active_jobs mutex poisoned"))?;
        jobs.insert(job_id.clone(), token.clone());
    }

    let app_handle = app.clone();
    let job_id_worker = job_id.clone();
    tauri::async_runtime::spawn(async move {
        let emitter = ThrottledTauriEmitter::new(app_handle.clone());
        let total: u64 = 10;
        let mut cancelled = false;

        for step in 1..=total {
            if token.is_cancelled() {
                cancelled = true;
                break;
            }
            tokio::time::sleep(Duration::from_millis(120)).await;
            let percent = (step as f32 / total as f32) * 100.0;
            emitter.on_progress(ProgressEvent {
                job_id: job_id_worker.clone(),
                phase: JobPhase::SystemCheck,
                current: step,
                total,
                percent,
                message: format!("foundation step {step}/{total}"),
                current_item: None,
            });
        }

        if let Some(app_state) = app_handle.try_state::<AppState>()
            && let Ok(mut jobs) = app_state.active_jobs.lock()
        {
            jobs.remove(&job_id_worker);
        }

        let _ = app_handle.emit(
            EVENT_JOB_COMPLETED,
            &JobCompletedDto {
                job_id: job_id_worker,
                summary_id: None,
                cancelled,
                message: if cancelled {
                    "foundation check cancelled".to_string()
                } else {
                    "foundation check completed".to_string()
                },
            },
        );
    });

    Ok(job_id)
}

/// Requests cooperative cancellation of a running background job.
#[tauri::command]
pub fn cancel_job(job_id: String, state: State<'_, AppState>) -> Result<bool, IpcError> {
    let jobs = state
        .active_jobs
        .lock()
        .map_err(|_| IpcError::internal("active_jobs mutex poisoned"))?;
    if let Some(token) = jobs.get(&job_id) {
        token.cancel();
        info!(%job_id, "cancellation requested");
        Ok(true)
    } else {
        Ok(false)
    }
}

/// Writes the built-in sample Markdown organization rules template to a user-selected path.
#[tauri::command]
pub fn save_sample_rules_md(path: String) -> Result<String, IpcError> {
    let target = std::path::PathBuf::from(path.trim());
    if target.as_os_str().is_empty() {
        return Err(IpcError::internal("rules markdown path is empty"));
    }
    if let Some(parent) = target.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).map_err(|e| IpcError::internal(e.to_string()))?;
    }
    std::fs::write(
        &target,
        folderpilot_core::classifier::DEFAULT_RULES_TEMPLATE_KO,
    )
    .map_err(|e| IpcError::internal(format!("failed to write sample rules markdown: {e}")))?;
    Ok(target.display().to_string())
}
