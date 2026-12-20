//! Thin Tauri IPC commands for transaction history, LIFO Undo, and startup crash recovery (Phase 8).

use crate::{
    dto::{IpcError, JobCompletedDto, JobFailedDto, StartScanResultDto},
    events::{EVENT_JOB_COMPLETED, EVENT_JOB_FAILED, ThrottledTauriEmitter},
    state::AppState,
};
use folderpilot_core::{
    cancel::CancelToken,
    models::{
        ExecutionOptions, TransactionItemRecord, TransactionRecord, TransactionStatus,
        TransactionType,
    },
    platform::LocalFileSystem,
    storage::{SettingsRepository, TransactionRepository},
    transaction::{
        PendingRecovery, UndoConflictPolicy, UndoPreflight, check_undo_eligibility,
        cleanup_verified_temp_files, execute_reverse_transaction, mark_journal_resolved,
        scan_pending_recoveries,
    },
};
use std::path::PathBuf;
use tauri::{AppHandle, Emitter, Manager, State};
use tracing::{error, info};
use uuid::Uuid;

/// Lists persisted transactions newest-first, optionally filtered by root directory.
#[tauri::command]
pub fn list_transactions(
    root_path: Option<String>,
    limit: Option<u32>,
    state: State<'_, AppState>,
) -> Result<Vec<TransactionRecord>, IpcError> {
    let db = state
        .db
        .lock()
        .map_err(|_| IpcError::internal("database mutex poisoned"))?;
    TransactionRepository::new(&db)
        .list_transactions(root_path.as_deref(), limit.unwrap_or(50))
        .map_err(IpcError::from)
}

/// Fetches item-level details for one transaction.
#[tauri::command]
pub fn get_transaction_detail(
    tx_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<TransactionItemRecord>, IpcError> {
    let db = state
        .db
        .lock()
        .map_err(|_| IpcError::internal("database mutex poisoned"))?;
    TransactionRepository::new(&db)
        .load_items(&tx_id)
        .map_err(IpcError::from)
}

/// Runs LIFO, existence, collision, and hash/size modification checks before Undo.
#[tauri::command]
pub fn check_undo_eligibility_cmd(
    tx_id: String,
    state: State<'_, AppState>,
) -> Result<UndoPreflight, IpcError> {
    let db = state
        .db
        .lock()
        .map_err(|_| IpcError::internal("database mutex poisoned"))?;
    let repo = TransactionRepository::new(&db);
    let tx = repo
        .get_transaction(&tx_id)
        .map_err(IpcError::from)?
        .ok_or_else(|| IpcError::internal("transaction not found"))?;
    let items = repo.load_items(&tx_id).map_err(IpcError::from)?;
    let has_newer = has_newer_active_organize_tx(&repo, &tx)?;

    Ok(check_undo_eligibility(
        &tx,
        &items,
        has_newer,
        &LocalFileSystem,
    ))
}

/// Executes a journaled reverse Undo transaction in a background blocking worker.
#[tauri::command]
pub fn execute_undo(
    tx_id: String,
    conflict_policy: UndoConflictPolicy,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<StartScanResultDto, IpcError> {
    let (target_tx, target_items, has_newer, integrity_mode, journal_dir) = {
        let db = state
            .db
            .lock()
            .map_err(|_| IpcError::internal("database mutex poisoned"))?;
        let repo = TransactionRepository::new(&db);
        let tx = repo
            .get_transaction(&tx_id)
            .map_err(IpcError::from)?
            .ok_or_else(|| IpcError::internal("transaction not found"))?;
        let items = repo.load_items(&tx_id).map_err(IpcError::from)?;
        let has_newer = has_newer_active_organize_tx(&repo, &tx)?;
        let settings = SettingsRepository::new(&db)
            .load()
            .map_err(IpcError::from)?;
        let journal_dir = journal_dir_from_state(&state);
        (tx, items, has_newer, settings.integrity_mode, journal_dir)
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

    tauri::async_runtime::spawn(async move {
        let emitter = ThrottledTauriEmitter::new(app_handle.clone());
        let w_job_id = job_id_worker.clone();
        let w_token = token.clone();
        let orig_tx_id = target_tx.id.clone();
        let options = ExecutionOptions::new(journal_dir, integrity_mode);

        let join_res = tokio::task::spawn_blocking(move || {
            execute_reverse_transaction(
                &w_job_id,
                TransactionType::Undo,
                &target_tx,
                &target_items,
                has_newer,
                conflict_policy,
                &options,
                &LocalFileSystem,
                &w_token,
                &emitter,
            )
        })
        .await;

        cleanup_job(&app_handle, &job_id_worker);

        match join_res {
            Ok(Ok(undo_out)) => {
                let undo_id = undo_out.transaction.id.clone();
                let summary_msg = format!(
                    "Undo completed: {} restored, {} skipped, {} failed",
                    undo_out.transaction.succeeded_items,
                    undo_out.transaction.skipped_items,
                    undo_out.transaction.failed_items
                );
                let persist = app_handle
                    .try_state::<AppState>()
                    .ok_or_else(|| IpcError::internal("app state unavailable"))
                    .and_then(|st| {
                        let db = st
                            .db
                            .lock()
                            .map_err(|_| IpcError::internal("database mutex poisoned"))?;
                        let repo = TransactionRepository::new(&db);
                        repo.save_execution(&undo_out).map_err(IpcError::from)?;
                        if undo_out.transaction.status == TransactionStatus::Completed {
                            repo.update_status(&orig_tx_id, TransactionStatus::Undone, false)
                                .map_err(IpcError::from)?;
                        }
                        Ok(())
                    });

                match persist {
                    Ok(()) => {
                        info!(%undo_id, %orig_tx_id, "undo persisted");
                        let _ = app_handle.emit(
                            EVENT_JOB_COMPLETED,
                            &JobCompletedDto {
                                job_id: job_id_worker,
                                summary_id: Some(undo_id),
                                cancelled: undo_out.transaction.status
                                    == TransactionStatus::Cancelled,
                                message: summary_msg,
                            },
                        );
                    }
                    Err(err) => {
                        error!(error = %err.message, "failed to persist undo");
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
            Ok(Err(err)) => {
                error!(code = err.code(), error = %err, "undo rejected");
                let _ = app_handle.emit(
                    EVENT_JOB_FAILED,
                    &JobFailedDto {
                        job_id: job_id_worker,
                        error_code: err.code().to_string(),
                        message: err.to_string(),
                        recoverable: true,
                    },
                );
            }
            Err(join_err) => {
                let _ = app_handle.emit(
                    EVENT_JOB_FAILED,
                    &JobFailedDto {
                        job_id: job_id_worker,
                        error_code: "WORKER_JOIN_ERROR".to_string(),
                        message: join_err.to_string(),
                        recoverable: true,
                    },
                );
            }
        }
    });

    Ok(StartScanResultDto { job_id })
}

/// Scans the external journals directory on startup for any unterminated transactions.
#[tauri::command]
pub fn check_pending_recovery(state: State<'_, AppState>) -> Vec<PendingRecovery> {
    let journal_dir = journal_dir_from_state(&state);
    scan_pending_recoveries(&journal_dir, &LocalFileSystem)
}

/// Cleans safe verified temp files or marks an interrupted journal manually resolved.
#[tauri::command]
pub fn resolve_recovery(
    journal_path: String,
    action: String,
    state: State<'_, AppState>,
) -> Result<u64, IpcError> {
    let journal_dir = journal_dir_from_state(&state);
    let target_path = PathBuf::from(&journal_path);
    // Security guard: ensure journal path lies inside our managed journals directory.
    let canonical_dir = std::fs::canonicalize(&journal_dir).unwrap_or(journal_dir);
    let canonical_target = std::fs::canonicalize(&target_path)
        .map_err(|e| IpcError::internal(format!("journal not accessible: {e}")))?;
    if !canonical_target.starts_with(&canonical_dir) {
        return Err(IpcError::internal(
            "invalid journal path outside managed directory",
        ));
    }

    let recoveries = scan_pending_recoveries(&canonical_dir, &LocalFileSystem);
    let rec = recoveries
        .into_iter()
        .find(|r| std::fs::canonicalize(&r.journal_path).ok().as_ref() == Some(&canonical_target))
        .ok_or_else(|| IpcError::internal("pending recovery journal not found"))?;

    match action.as_str() {
        "cleanup_temps" => {
            let cleaned =
                cleanup_verified_temp_files(&rec, &LocalFileSystem).map_err(IpcError::from)?;
            Ok(cleaned)
        }
        "dismiss" => {
            let _ = cleanup_verified_temp_files(&rec, &LocalFileSystem);
            mark_journal_resolved(&canonical_target, &rec.tx_id, "manual_dismiss")
                .map_err(IpcError::from)?;
            Ok(0)
        }
        _ => Err(IpcError::internal("unsupported recovery action")),
    }
}

fn has_newer_active_organize_tx(
    repo: &TransactionRepository<'_>,
    tx: &TransactionRecord,
) -> Result<bool, IpcError> {
    let all = repo
        .list_transactions(Some(&tx.root_path), 200)
        .map_err(IpcError::from)?;
    let has_newer = all.iter().any(|other| {
        other.id != tx.id
            && other.tx_type == TransactionType::Organize
            && other.status == TransactionStatus::Completed
            && other.started_at > tx.started_at
    });
    Ok(has_newer)
}

fn journal_dir_from_state(state: &State<'_, AppState>) -> PathBuf {
    state
        .log_dir
        .parent()
        .unwrap_or(&state.log_dir)
        .join("journals")
}

fn cleanup_job(app: &AppHandle, job_id: &str) {
    if let Some(state) = app.try_state::<AppState>()
        && let Ok(mut jobs) = state.active_jobs.lock()
    {
        jobs.remove(job_id);
    }
}
