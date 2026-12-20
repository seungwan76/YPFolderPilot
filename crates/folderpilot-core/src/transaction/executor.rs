//! Safe transaction executor accepting ONLY [`ApprovedPlan`] (Type-State gate).
//!
//! Enforces:
//! - RootGuard containment on every source, target, create, and remove path
//! - Pre-flight staleness check (`PlanStale`) & disk free-space check (`DiskFull`)
//! - External append-only NDJSON Journal `fsync` before every mutation
//! - No overwrite ever (`AUTO_RENAME` with `stem (1).ext` loop + no-replace OS rename)
//! - Same-volume atomic rename vs cross-volume `copy -> fsync -> BLAKE3 verify -> promote -> delete`
//! - Read-only attribute preservation/restoration
//! - Transient `FileLocked` backoff retry
//! - Safe-checkpoint cooperative cancellation

use crate::{
    cancel::CancelToken,
    config::IntegrityMode,
    error::CoreError,
    events::{JobPhase, ProgressEvent, ProgressSink},
    models::{
        ApprovedPlan, ExecutionOptions, PlanOpType, TransactionItemRecord, TransactionItemStatus,
        TransactionRecord, TransactionStatus, TransactionType, TransferMethod,
    },
    platform::{FileSystem, RootGuard, windows},
    transaction::journal::{JOURNAL_VERSION, JournalRecord, JournalWriter, journal_now},
    utc_now_rfc3339,
};
use std::{
    path::{Path, PathBuf},
    time::Duration,
};
use tracing::{error, info, warn};
use uuid::Uuid;

const MAX_COLLISION_ATTEMPTS: usize = 1_000;

/// Output produced by [`execute_approved_plan`].
#[derive(Debug, Clone)]
pub struct TransactionExecutionOutput {
    /// Final transaction summary record.
    pub transaction: TransactionRecord,
    /// Per-item execution records for SQLite history and Undo/Rollback.
    pub items: Vec<TransactionItemRecord>,
}

/// Executes an explicitly approved organization plan safely with WAL-style journaling.
///
/// # Errors
/// Returns [`CoreError::PathOutsideRoot`], [`CoreError::PlanStale`], or [`CoreError::Transaction`]
/// if pre-flight checks or journal creation fail before any mutation starts. Once execution starts,
/// item-level errors produce a `TransactionExecutionOutput` with `PARTIAL_FAILED`/`CANCELLED`
/// status so callers can always persist the exact journaled state and offer Rollback.
pub fn execute_approved_plan(
    job_id: &str,
    approved: &ApprovedPlan,
    options: &ExecutionOptions,
    fs: &dyn FileSystem,
    cancel: &CancelToken,
    progress: &dyn ProgressSink,
) -> Result<TransactionExecutionOutput, CoreError> {
    let plan = approved.plan();
    let root_path = Path::new(&plan.root_path);
    let guard = RootGuard::new(root_path)?;

    // Reject storing journals inside the root directory to prevent self-mutation/deletion.
    if guard.validate_new_target(&options.journal_dir).is_ok() {
        return Err(CoreError::InvalidConfig {
            reason:
                "transaction journal directory must reside outside the organized root directory"
                    .to_string(),
        });
    }

    let enabled_items: Vec<_> = plan.items.iter().filter(|i| i.enabled).collect();
    let total_items = enabled_items.len() as u64;
    let tx_id = format!("tx_{}", Uuid::now_v7());
    let started_at = utc_now_rfc3339();

    // 1) Pre-flight: validate RootGuard + source existence (PlanStale check) + compute move bytes.
    let mut preflight_sizes: Vec<u64> = Vec::with_capacity(enabled_items.len());
    let mut total_move_bytes: u64 = 0;
    for item in &enabled_items {
        match item.op_type {
            PlanOpType::CreateDir => {
                guard.validate_new_target(Path::new(&item.target_rel_path))?;
                preflight_sizes.push(0);
            }
            PlanOpType::MoveFile | PlanOpType::MoveDir => {
                let src_abs = guard.validate_new_target(Path::new(&item.source_rel_path))?;
                let _dst_abs = guard.validate_new_target(Path::new(&item.target_rel_path))?;
                let meta = fs
                    .symlink_metadata(&src_abs)
                    .map_err(|_| CoreError::PlanStale {
                        plan_id: plan.id.clone(),
                        reason: format!("source no longer accessible: '{}'", item.source_rel_path),
                    })?;
                if meta.attributes.reparse_point {
                    return Err(CoreError::PathOutsideRoot {
                        attempted: src_abs,
                        root: guard.display_root().to_path_buf(),
                    });
                }
                preflight_sizes.push(meta.size_bytes);
                total_move_bytes = total_move_bytes.saturating_add(meta.size_bytes);
            }
            PlanOpType::RemoveEmptyDir => {
                guard.validate_new_target(Path::new(&item.source_rel_path))?;
                preflight_sizes.push(0);
            }
        }
    }

    // 2) Pre-flight free disk space check (same-volume minimum buffer).
    if let Some(free) = fs.free_space(guard.canonical_root())
        && free < options.min_same_volume_free_bytes
    {
        return Err(CoreError::Transaction {
            tx_id,
            reason: format!(
                "insufficient disk space: {} bytes free (minimum {} required)",
                free, options.min_same_volume_free_bytes
            ),
        });
    }

    // 3) Create and fsync external append-only NDJSON journal BEFORE mutating anything.
    let mut journal = JournalWriter::create(&options.journal_dir, &tx_id)?;
    let journal_path_str = journal.path().display().to_string();

    journal.append_synced(&JournalRecord::TxHeader {
        v: JOURNAL_VERSION,
        tx_id: tx_id.clone(),
        plan_id: Some(plan.id.clone()),
        plan_hash: Some(plan.plan_hash.clone()),
        root_path: guard.display_root().display().to_string(),
        tx_type: TransactionType::Organize.as_db_str().to_string(),
        integrity_mode: format!("{:?}", options.integrity_mode),
        total_items,
        ts: journal_now(),
    })?;

    let mut tx_items: Vec<TransactionItemRecord> = Vec::with_capacity(enabled_items.len());
    for (idx, item) in enabled_items.iter().enumerate() {
        let item_id = format!("ti_{}", Uuid::now_v7());
        let src_display = if item.source_rel_path.is_empty() {
            String::new()
        } else {
            guard
                .display_root()
                .join(&item.source_rel_path)
                .display()
                .to_string()
        };
        let planned_dst_display = if item.target_rel_path.is_empty() {
            String::new()
        } else {
            guard
                .display_root()
                .join(&item.target_rel_path)
                .display()
                .to_string()
        };

        journal.append_synced(&JournalRecord::PlanItem {
            seq: item.seq_order,
            item_id: item_id.clone(),
            op: item.op_type.as_db_str().to_string(),
            src: src_display.clone(),
            planned_target: planned_dst_display.clone(),
            size: preflight_sizes[idx],
            ts: journal_now(),
        })?;

        tx_items.push(TransactionItemRecord {
            id: item_id,
            transaction_id: tx_id.clone(),
            seq_order: item.seq_order,
            op_type: item.op_type.as_db_str().to_string(),
            transfer_method: None,
            source_path: src_display,
            planned_target_path: planned_dst_display,
            actual_target_path: None,
            size_bytes: preflight_sizes[idx],
            hash_before: None,
            hash_after: None,
            file_id_before: None,
            status: TransactionItemStatus::Pending,
            error_code: None,
            error_message: None,
            updated_at: utc_now_rfc3339(),
        });
    }

    info!(
        %tx_id,
        plan_id = %plan.id,
        total_items,
        total_move_bytes,
        "starting journaled transaction execution"
    );

    let mut succeeded: u64 = 0;
    let mut failed: u64 = 0;
    let mut skipped: u64 = 0;
    let mut cancelled = false;
    let mut fatal_error: Option<String> = None;

    for (idx, plan_item) in enabled_items.iter().enumerate() {
        if cancel.is_cancelled() {
            cancelled = true;
            break;
        }

        let rec = &mut tx_items[idx];
        let exec_res = match plan_item.op_type {
            PlanOpType::CreateDir => execute_create_dir(&guard, rec, &mut journal, fs),
            PlanOpType::MoveFile | PlanOpType::MoveDir => execute_move(
                &tx_id,
                &guard,
                plan_item.op_type,
                rec,
                &mut journal,
                fs,
                options,
            ),
            PlanOpType::RemoveEmptyDir => execute_remove_empty_dir(&guard, rec, &mut journal, fs),
        };

        rec.updated_at = utc_now_rfc3339();
        match exec_res {
            Ok(Outcome::Done) => succeeded += 1,
            Ok(Outcome::Skipped) => skipped += 1,
            Err(err) => {
                failed += 1;
                let code = err.code().to_string();
                let msg = err.to_string();
                rec.status = TransactionItemStatus::Failed;
                rec.error_code = Some(code.clone());
                rec.error_message = Some(msg.clone());
                let _ = journal.append_synced(&JournalRecord::ItemFailed {
                    seq: rec.seq_order,
                    item_id: rec.id.clone(),
                    error_code: code,
                    error_message: msg.clone(),
                    ts: journal_now(),
                });
                error!(%tx_id, seq = rec.seq_order, error = %msg, "transaction item failed");
                // Abort on fatal integrity / disk / journal failures to protect data.
                fatal_error = Some(msg);
                break;
            }
        }

        let done = idx as u64 + 1;
        let pct = if total_items == 0 {
            100.0
        } else {
            (done as f32 / total_items as f32) * 100.0
        };
        progress.on_progress(ProgressEvent {
            job_id: job_id.to_string(),
            phase: JobPhase::Organizing,
            current: done,
            total: total_items,
            percent: pct,
            message: format!("Organizing {done}/{total_items}"),
            current_item: Some(if plan_item.source_rel_path.is_empty() {
                plan_item.target_rel_path.clone()
            } else {
                plan_item.source_rel_path.clone()
            }),
        });
    }

    let status = if cancelled {
        let remaining = total_items.saturating_sub(succeeded + skipped + failed);
        let _ = journal.append_synced(&JournalRecord::TxCancelled {
            tx_id: tx_id.clone(),
            succeeded,
            remaining,
            ts: journal_now(),
        });
        TransactionStatus::Cancelled
    } else if let Some(ref reason) = fatal_error {
        let _ = journal.append_synced(&JournalRecord::TxFailed {
            tx_id: tx_id.clone(),
            reason: reason.clone(),
            ts: journal_now(),
        });
        TransactionStatus::PartialFailed
    } else {
        journal.append_synced(&JournalRecord::TxCommitted {
            tx_id: tx_id.clone(),
            succeeded,
            failed,
            skipped,
            ts: journal_now(),
        })?;
        TransactionStatus::Completed
    };

    let transaction = TransactionRecord {
        id: tx_id,
        plan_id: Some(plan.id.clone()),
        root_path: guard.display_root().display().to_string(),
        tx_type: TransactionType::Organize,
        parent_tx_id: None,
        journal_path: journal_path_str,
        status,
        integrity_mode: options.integrity_mode,
        total_items,
        succeeded_items: succeeded,
        failed_items: failed,
        skipped_items: skipped,
        rollback_eligible: succeeded > 0,
        started_at,
        completed_at: Some(utc_now_rfc3339()),
        error_summary: fatal_error,
    };

    Ok(TransactionExecutionOutput {
        transaction,
        items: tx_items,
    })
}

enum Outcome {
    Done,
    Skipped,
}

fn execute_create_dir(
    guard: &RootGuard,
    rec: &mut TransactionItemRecord,
    journal: &mut JournalWriter,
    fs: &dyn FileSystem,
) -> Result<Outcome, CoreError> {
    let target = guard.validate_new_target(Path::new(&rec.planned_target_path))?;
    let display = windows::strip_extended_prefix(&target)
        .display()
        .to_string();
    rec.transfer_method = Some(TransferMethod::Mkdir);
    rec.actual_target_path = Some(display.clone());

    if fs.exists(&target) {
        rec.status = TransactionItemStatus::Skipped;
        journal.append_synced(&JournalRecord::ItemSkipped {
            seq: rec.seq_order,
            item_id: rec.id.clone(),
            reason: "directory already exists".to_string(),
            ts: journal_now(),
        })?;
        return Ok(Outcome::Skipped);
    }

    journal.append_synced(&JournalRecord::ItemIntent {
        seq: rec.seq_order,
        item_id: rec.id.clone(),
        actual_target: display.clone(),
        method: TransferMethod::Mkdir,
        file_id: None,
        hash_before: None,
        ts: journal_now(),
    })?;
    rec.status = TransactionItemStatus::IntentLogged;

    fs.create_dir_all(&target)?;
    rec.status = TransactionItemStatus::Moved;
    journal.append_synced(&JournalRecord::ItemDone {
        seq: rec.seq_order,
        item_id: rec.id.clone(),
        actual_target: display,
        hash_after: None,
        ts: journal_now(),
    })?;
    Ok(Outcome::Done)
}

fn execute_remove_empty_dir(
    guard: &RootGuard,
    rec: &mut TransactionItemRecord,
    journal: &mut JournalWriter,
    fs: &dyn FileSystem,
) -> Result<Outcome, CoreError> {
    let src = guard.validate_new_target(Path::new(&rec.source_path))?;
    rec.transfer_method = Some(TransferMethod::Rmdir);

    journal.append_synced(&JournalRecord::ItemIntent {
        seq: rec.seq_order,
        item_id: rec.id.clone(),
        actual_target: String::new(),
        method: TransferMethod::Rmdir,
        file_id: None,
        hash_before: None,
        ts: journal_now(),
    })?;
    rec.status = TransactionItemStatus::IntentLogged;

    if fs.remove_empty_dir_strict(&src)? {
        rec.status = TransactionItemStatus::Moved;
        journal.append_synced(&JournalRecord::ItemDone {
            seq: rec.seq_order,
            item_id: rec.id.clone(),
            actual_target: String::new(),
            hash_after: None,
            ts: journal_now(),
        })?;
        Ok(Outcome::Done)
    } else {
        rec.status = TransactionItemStatus::Skipped;
        journal.append_synced(&JournalRecord::ItemSkipped {
            seq: rec.seq_order,
            item_id: rec.id.clone(),
            reason: "directory not empty or already missing".to_string(),
            ts: journal_now(),
        })?;
        Ok(Outcome::Skipped)
    }
}

fn execute_move(
    tx_id: &str,
    guard: &RootGuard,
    op_type: PlanOpType,
    rec: &mut TransactionItemRecord,
    journal: &mut JournalWriter,
    fs: &dyn FileSystem,
    options: &ExecutionOptions,
) -> Result<Outcome, CoreError> {
    let src = guard.validate_new_target(Path::new(&rec.source_path))?;
    let planned_dst = guard.validate_new_target(Path::new(&rec.planned_target_path))?;
    let src_meta = fs.symlink_metadata(&src)?;
    let was_readonly = src_meta.attributes.read_only;
    rec.file_id_before = src_meta.file_id.clone();

    if let Some(parent) = planned_dst.parent()
        && !fs.exists(parent)
    {
        fs.create_dir_all(parent)?;
    }

    // Resolve safe non-colliding destination path (`stem (1).ext` if occupied).
    let actual_dst = resolve_non_colliding_target(&planned_dst, fs)?;
    let actual_dst_display = windows::strip_extended_prefix(&actual_dst)
        .display()
        .to_string();
    rec.actual_target_path = Some(actual_dst_display.clone());

    let src_vol = src_meta.volume_id.clone().or_else(|| fs.volume_id(&src));
    let dst_parent = actual_dst.parent().unwrap_or(guard.canonical_root());
    let dst_vol = fs.volume_id(dst_parent);
    let is_cross_volume = matches!((&src_vol, &dst_vol), (Some(a), Some(b)) if a != b);
    let is_file = op_type == PlanOpType::MoveFile;

    let hash_before =
        if is_file && (is_cross_volume || options.integrity_mode == IntegrityMode::Paranoid) {
            Some(fs.hash_file(&src)?)
        } else {
            None
        };
    rec.hash_before = hash_before.clone();

    let method = if is_cross_volume {
        TransferMethod::CopyVerifyDelete
    } else {
        TransferMethod::RenameAtomic
    };
    rec.transfer_method = Some(method);

    journal.append_synced(&JournalRecord::ItemIntent {
        seq: rec.seq_order,
        item_id: rec.id.clone(),
        actual_target: actual_dst_display.clone(),
        method,
        file_id: rec.file_id_before.clone(),
        hash_before: hash_before.clone(),
        ts: journal_now(),
    })?;
    rec.status = TransactionItemStatus::IntentLogged;

    if !is_cross_volume {
        match retry_on_lock(&options.lock_retry_delays_ms, || {
            fs.rename_no_replace(&src, &actual_dst)
        }) {
            Ok(()) => {
                // Verify post-move integrity.
                let hash_after = if is_file && options.integrity_mode == IntegrityMode::Paranoid {
                    let h = fs.hash_file(&actual_dst)?;
                    if hash_before.as_deref() != Some(h.as_str()) {
                        return Err(CoreError::Transaction {
                            tx_id: tx_id.to_string(),
                            reason: format!(
                                "BLAKE3 mismatch after rename on '{}'",
                                rec.source_path
                            ),
                        });
                    }
                    Some(h)
                } else {
                    None
                };

                rec.hash_after = hash_after.clone();
                rec.status = TransactionItemStatus::Moved;
                journal.append_synced(&JournalRecord::ItemDone {
                    seq: rec.seq_order,
                    item_id: rec.id.clone(),
                    actual_target: actual_dst_display,
                    hash_after,
                    ts: journal_now(),
                })?;
                return Ok(Outcome::Done);
            }
            Err(err) if is_cross_device_core_error(&err) && is_file => {
                warn!(%tx_id, path = %rec.source_path, "rename returned cross-device error; falling back to copy-verify-delete");
                rec.transfer_method = Some(TransferMethod::CopyVerifyDelete);
            }
            Err(err) => return Err(err),
        }
    }

    // Cross-volume Copy -> fsync -> BLAKE3 verify -> promote -> delete source.
    if !is_file {
        return Err(CoreError::Transaction {
            tx_id: tx_id.to_string(),
            reason: format!(
                "cross-volume atomic directory move is not yet supported for '{}'",
                rec.source_path
            ),
        });
    }

    // Free-space pre-check on target volume before copying.
    if let Some(free) = fs.free_space(dst_parent) {
        let required = rec
            .size_bytes
            .saturating_add(rec.size_bytes / 20)
            .saturating_add(options.cross_volume_overhead_bytes);
        if free < required {
            return Err(CoreError::Transaction {
                tx_id: tx_id.to_string(),
                reason: format!(
                    "insufficient destination disk space for cross-volume copy ({free} bytes free, need {required})"
                ),
            });
        }
    }

    let expected_hash = match hash_before {
        Some(h) => h,
        None => {
            let h = fs.hash_file(&src)?;
            rec.hash_before = Some(h.clone());
            h
        }
    };

    let tmp_name = format!(
        "{}.fp_tmp_{tx_id}",
        actual_dst
            .file_name()
            .map_or_else(|| "file".to_string(), |n| n.to_string_lossy().into_owned())
    );
    let tmp_dst = dst_parent.join(tmp_name);
    let tmp_display = windows::strip_extended_prefix(&tmp_dst)
        .display()
        .to_string();

    rec.status = TransactionItemStatus::Copying;
    journal.append_synced(&JournalRecord::ItemCopying {
        seq: rec.seq_order,
        item_id: rec.id.clone(),
        temp_path: tmp_display,
        ts: journal_now(),
    })?;

    if let Err(err) = fs.copy_file_synced(&src, &tmp_dst) {
        let _ = fs.remove_file(&tmp_dst);
        return Err(err);
    }

    let copied_hash = match fs.hash_file(&tmp_dst) {
        Ok(h) => h,
        Err(err) => {
            let _ = fs.remove_file(&tmp_dst);
            return Err(err);
        }
    };

    if copied_hash != expected_hash {
        let _ = fs.remove_file(&tmp_dst);
        return Err(CoreError::Transaction {
            tx_id: tx_id.to_string(),
            reason: format!(
                "HASH_MISMATCH_AFTER_COPY on '{}': original preserved",
                rec.source_path
            ),
        });
    }

    fs.rename_no_replace(&tmp_dst, &actual_dst)?;
    if was_readonly {
        let _ = fs.set_readonly(&actual_dst, true);
    }

    rec.hash_after = Some(copied_hash.clone());
    rec.status = TransactionItemStatus::CopiedVerified;
    journal.append_synced(&JournalRecord::ItemCopiedVerified {
        seq: rec.seq_order,
        item_id: rec.id.clone(),
        actual_target: actual_dst_display.clone(),
        hash_after: copied_hash.clone(),
        ts: journal_now(),
    })?;

    // Clear read-only on source only after verified copy is promoted.
    if was_readonly {
        let _ = fs.set_readonly(&src, false);
    }
    retry_on_lock(&options.lock_retry_delays_ms, || fs.remove_file(&src))?;

    rec.status = TransactionItemStatus::Moved;
    journal.append_synced(&JournalRecord::ItemDone {
        seq: rec.seq_order,
        item_id: rec.id.clone(),
        actual_target: actual_dst_display,
        hash_after: Some(copied_hash),
        ts: journal_now(),
    })?;
    Ok(Outcome::Done)
}

/// Resolves a non-colliding destination path (`stem (1).ext`, `stem (2).ext`, ...).
pub(crate) fn resolve_non_colliding_target(
    planned: &Path,
    fs: &dyn FileSystem,
) -> Result<PathBuf, CoreError> {
    if !fs.exists(planned) {
        return Ok(planned.to_path_buf());
    }

    let parent = planned.parent().unwrap_or_else(|| Path::new("."));
    let file_name = planned
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let (stem, ext) = match file_name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s.to_string(), Some(e.to_string())),
        _ => (file_name, None),
    };

    for idx in 1..=MAX_COLLISION_ATTEMPTS {
        let candidate_name = match &ext {
            Some(e) => format!("{stem} ({idx}).{e}"),
            None => format!("{stem} ({idx})"),
        };
        let candidate = parent.join(candidate_name);
        if !fs.exists(&candidate) {
            return Ok(candidate);
        }
    }

    Err(CoreError::Transaction {
        tx_id: "collision".to_string(),
        reason: format!(
            "exceeded {MAX_COLLISION_ATTEMPTS} safe rename attempts for '{}'",
            planned.display()
        ),
    })
}

fn retry_on_lock<F>(delays_ms: &[u64], mut op: F) -> Result<(), CoreError>
where
    F: FnMut() -> Result<(), CoreError>,
{
    let mut last_err = None;
    for attempt in 0..=delays_ms.len() {
        match op() {
            Ok(()) => return Ok(()),
            Err(err @ CoreError::FileLocked { .. }) if attempt < delays_ms.len() => {
                let wait = delays_ms[attempt];
                if wait > 0 {
                    std::thread::sleep(Duration::from_millis(wait));
                }
                last_err = Some(err);
            }
            Err(err) => return Err(err),
        }
    }
    Err(last_err.unwrap_or_else(|| CoreError::Transaction {
        tx_id: "lock".to_string(),
        reason: "file remained locked after retries".to_string(),
    }))
}

fn is_cross_device_core_error(err: &CoreError) -> bool {
    matches!(err, CoreError::FileSystem { source, .. } if windows::is_cross_device_error(source))
}
