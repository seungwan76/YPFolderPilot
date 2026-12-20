//! Thin Tauri IPC command executing an explicitly approved organization plan (Phase 7).

use crate::{
    dto::{IpcError, JobCompletedDto, JobFailedDto, StartScanResultDto},
    events::{EVENT_JOB_COMPLETED, EVENT_JOB_FAILED, ThrottledTauriEmitter},
    state::AppState,
};
use folderpilot_core::{
    cancel::CancelToken,
    models::{ApprovedPlan, ExecutionOptions, PlanStatus, TransactionStatus},
    platform::LocalFileSystem,
    storage::{PlanRepository, SettingsRepository, TransactionRepository},
    transaction::execute_approved_plan,
};
use tauri::{AppHandle, Emitter, Manager, State};
use tracing::{error, info};
use uuid::Uuid;

/// Executes an explicitly approved organization plan inside a journaled transaction.
///
/// Requires exact `plan_hash` match and `user_confirmed == true` via [`ApprovedPlan::approve`].
#[tauri::command]
pub fn execute_plan(
    plan_id: String,
    plan_hash: String,
    user_confirmed: bool,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<StartScanResultDto, IpcError> {
    let (approved, integrity_mode, journal_dir) = {
        let db = state
            .db
            .lock()
            .map_err(|_| IpcError::internal("database mutex poisoned"))?;
        let plan_repo = PlanRepository::new(&db);
        let plan = plan_repo
            .load_plan(&plan_id)
            .map_err(IpcError::from)?
            .ok_or_else(|| IpcError::internal("organization plan not found"))?;
        let approved =
            ApprovedPlan::approve(plan, &plan_hash, user_confirmed).map_err(IpcError::from)?;
        let settings = SettingsRepository::new(&db)
            .load()
            .map_err(IpcError::from)?;
        let journal_dir = state
            .log_dir
            .parent()
            .unwrap_or(&state.log_dir)
            .join("journals");
        (approved, settings.integrity_mode, journal_dir)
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
        let w_plan_id = approved.plan().id.clone();
        let w_approved_at = approved.approved_at().to_string();
        let options = ExecutionOptions::new(journal_dir, integrity_mode);

        let join_res = tokio::task::spawn_blocking(move || {
            execute_approved_plan(
                &w_job_id,
                &approved,
                &options,
                &LocalFileSystem,
                &w_token,
                &emitter,
            )
        })
        .await;

        cleanup_job(&app_handle, &job_id_worker);

        match join_res {
            Ok(Ok(output)) => {
                let tx_id = output.transaction.id.clone();
                let cancelled = output.transaction.status == TransactionStatus::Cancelled;
                let partial_failed = output.transaction.status == TransactionStatus::PartialFailed;
                let summary_msg = format!(
                    "Transaction {tx_id}: {} succeeded, {} skipped, {} failed",
                    output.transaction.succeeded_items,
                    output.transaction.skipped_items,
                    output.transaction.failed_items
                );

                let persist_res = app_handle
                    .try_state::<AppState>()
                    .ok_or_else(|| IpcError::internal("app state unavailable"))
                    .and_then(|st| {
                        let db = st
                            .db
                            .lock()
                            .map_err(|_| IpcError::internal("database mutex poisoned"))?;
                        TransactionRepository::new(&db)
                            .save_execution(&output)
                            .map_err(IpcError::from)?;
                        PlanRepository::new(&db)
                            .update_status(&w_plan_id, PlanStatus::Executed, Some(&w_approved_at))
                            .map_err(IpcError::from)?;
                        Ok(())
                    });

                match persist_res {
                    Ok(()) => {
                        info!(%tx_id, status = ?output.transaction.status, "transaction persisted");
                        if partial_failed {
                            let _ = app_handle.emit(
                                EVENT_JOB_FAILED,
                                &JobFailedDto {
                                    job_id: job_id_worker,
                                    error_code: "PARTIAL_FAILED".to_string(),
                                    message: output
                                        .transaction
                                        .error_summary
                                        .unwrap_or(summary_msg),
                                    recoverable: true,
                                },
                            );
                        } else {
                            let _ = app_handle.emit(
                                EVENT_JOB_COMPLETED,
                                &JobCompletedDto {
                                    job_id: job_id_worker,
                                    summary_id: Some(tx_id),
                                    cancelled,
                                    message: summary_msg,
                                },
                            );
                        }
                    }
                    Err(err) => {
                        error!(error = %err.message, "failed to persist transaction");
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
                error!(code = err.code(), error = %err, "transaction aborted in pre-flight");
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
            Err(join_err) => {
                error!(error = %join_err, "execute worker join error");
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

fn cleanup_job(app: &AppHandle, job_id: &str) {
    if let Some(state) = app.try_state::<AppState>()
        && let Ok(mut jobs) = state.active_jobs.lock()
    {
        jobs.remove(job_id);
    }
}
