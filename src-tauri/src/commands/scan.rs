//! Thin Tauri IPC commands exposing directory validation, scanning, and metadata pagination.

use crate::{
    dto::{IpcError, JobCompletedDto, JobFailedDto, StartScanResultDto},
    events::{EVENT_JOB_COMPLETED, EVENT_JOB_FAILED, ThrottledTauriEmitter},
    state::AppState,
};
use folderpilot_core::{
    cancel::CancelToken,
    models::{
        PagedResult, RootInfo, ScanItemFilter, ScanOptions, ScanSession, ScanSessionStatus,
        ScannedItem,
    },
    platform::LocalFileSystem,
    scanner::{scan_directory, validate_root},
    storage::{ScanRepository, SettingsRepository},
};
use std::path::PathBuf;
use tauri::{AppHandle, Emitter, Manager, State};
use tracing::{error, info};
use uuid::Uuid;

/// Validates a user-selected directory path and returns root metadata and managed folder status.
#[tauri::command]
pub fn select_and_validate_root(path: String) -> Result<RootInfo, IpcError> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err(IpcError::internal("root directory path cannot be empty"));
    }
    validate_root(PathBuf::from(trimmed).as_path(), &LocalFileSystem).map_err(IpcError::from)
}

/// Starts a non-blocking background directory scan (Read-Only) and persists results to SQLite.
#[tauri::command]
pub fn start_scan(
    root_path: String,
    options: Option<ScanOptions>,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<StartScanResultDto, IpcError> {
    let trimmed = root_path.trim();
    if trimmed.is_empty() {
        return Err(IpcError::internal("root directory path cannot be empty"));
    }

    let effective_options = match options {
        Some(opts) => opts,
        None => {
            let db = state
                .db
                .lock()
                .map_err(|_| IpcError::internal("database mutex poisoned"))?;
            let settings = SettingsRepository::new(&db)
                .load()
                .map_err(IpcError::from)?;
            let mut exclude_patterns = settings.exclude_patterns;
            if let Some(rules_path) = settings.rules_md_path.as_deref()
                && !rules_path.trim().is_empty()
                && let Ok((_, rules)) = folderpilot_core::classifier::load_rules_markdown_file(
                    std::path::Path::new(rules_path.trim()),
                )
            {
                for pat in rules.never_touch_patterns {
                    if !exclude_patterns.contains(&pat) {
                        exclude_patterns.push(pat);
                    }
                }
            }
            ScanOptions {
                move_unit_mode: settings.move_unit_mode,
                rerun_mode: settings.rerun_mode,
                reclassify_resources_on_rerun: settings.reclassify_resources_on_rerun,
                include_hidden: settings.include_hidden,
                exclude_patterns,
            }
        }
    };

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
    let root_buf = PathBuf::from(trimmed);

    tauri::async_runtime::spawn(async move {
        let emitter = ThrottledTauriEmitter::new(app_handle.clone());
        let scan_job_id = job_id_worker.clone();
        let scan_token = token.clone();

        let join_result = tokio::task::spawn_blocking(move || {
            scan_directory(
                &scan_job_id,
                &root_buf,
                &effective_options,
                &LocalFileSystem,
                &scan_token,
                &emitter,
            )
        })
        .await;

        let outcome = match join_result {
            Ok(inner) => inner,
            Err(join_err) => {
                error!(error = %join_err, "scan worker task panicked or failed to join");
                cleanup_job(&app_handle, &job_id_worker);
                let _ = app_handle.emit(
                    EVENT_JOB_FAILED,
                    &JobFailedDto {
                        job_id: job_id_worker,
                        error_code: "WORKER_JOIN_ERROR".to_string(),
                        message: join_err.to_string(),
                        recoverable: true,
                    },
                );
                return;
            }
        };

        cleanup_job(&app_handle, &job_id_worker);

        match outcome {
            Ok(output) => {
                let session_id = output.session.id.clone();
                let cancelled = output.session.status == ScanSessionStatus::Cancelled;
                let summary_msg = format!(
                    "Scanned {} files, {} folders ({} warnings)",
                    output.session.total_files,
                    output.session.total_dirs,
                    output.session.warning_count
                );

                let save_res = app_handle
                    .try_state::<AppState>()
                    .ok_or_else(|| IpcError::internal("app state unavailable"))
                    .and_then(|st| {
                        let db = st
                            .db
                            .lock()
                            .map_err(|_| IpcError::internal("database mutex poisoned"))?;
                        ScanRepository::new(&db)
                            .save_scan_output(&output)
                            .map_err(IpcError::from)
                    });

                match save_res {
                    Ok(()) => {
                        info!(%session_id, cancelled, "scan session persisted");
                        let _ = app_handle.emit(
                            EVENT_JOB_COMPLETED,
                            &JobCompletedDto {
                                job_id: job_id_worker,
                                summary_id: Some(session_id),
                                cancelled,
                                message: summary_msg,
                            },
                        );
                    }
                    Err(err) => {
                        error!(error = %err.message, "failed to persist scan session");
                        let _ = app_handle.emit(
                            EVENT_JOB_FAILED,
                            &JobFailedDto {
                                job_id: job_id_worker,
                                error_code: err.code,
                                message: err.message,
                                recoverable: err.recoverable,
                            },
                        );
                    }
                }
            }
            Err(err) => {
                error!(code = err.code(), error = %err, "scan failed");
                let _ = app_handle.emit(
                    EVENT_JOB_FAILED,
                    &JobFailedDto {
                        job_id: job_id_worker,
                        error_code: err.code().to_string(),
                        message: err.to_string(),
                        recoverable: !err.is_fatal(),
                    },
                );
            }
        }
    });

    Ok(StartScanResultDto { job_id })
}

/// Returns metadata for a single persisted scan session.
#[tauri::command]
pub fn get_scan_session(
    session_id: String,
    state: State<'_, AppState>,
) -> Result<Option<ScanSession>, IpcError> {
    let db = state
        .db
        .lock()
        .map_err(|_| IpcError::internal("database mutex poisoned"))?;
    ScanRepository::new(&db)
        .get_session(&session_id)
        .map_err(IpcError::from)
}

/// Lists recent scan sessions, optionally filtered by root path.
#[tauri::command]
pub fn list_scan_sessions(
    root_path: Option<String>,
    limit: Option<u32>,
    state: State<'_, AppState>,
) -> Result<Vec<ScanSession>, IpcError> {
    let db = state
        .db
        .lock()
        .map_err(|_| IpcError::internal("database mutex poisoned"))?;
    ScanRepository::new(&db)
        .list_sessions(root_path.as_deref(), limit.unwrap_or(20))
        .map_err(IpcError::from)
}

/// Queries paginated scanned file and directory entries with optional filters.
#[tauri::command]
pub fn get_scan_items(
    session_id: String,
    page: u32,
    page_size: u32,
    filter: Option<ScanItemFilter>,
    state: State<'_, AppState>,
) -> Result<PagedResult<ScannedItem>, IpcError> {
    let db = state
        .db
        .lock()
        .map_err(|_| IpcError::internal("database mutex poisoned"))?;
    ScanRepository::new(&db)
        .query_items(&session_id, page, page_size, filter.as_ref())
        .map_err(IpcError::from)
}

fn cleanup_job(app: &AppHandle, job_id: &str) {
    if let Some(state) = app.try_state::<AppState>()
        && let Ok(mut jobs) = state.active_jobs.lock()
    {
        jobs.remove(job_id);
    }
}
