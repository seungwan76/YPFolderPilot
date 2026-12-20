//! LIFO-enforced Undo engine with conflict/modification preflight checks
//! and reverse-order journaled restoration (`docs/transaction-and-recovery.md` §8).

use crate::{
    cancel::CancelToken,
    error::CoreError,
    events::{JobPhase, ProgressEvent, ProgressSink},
    models::{
        ExecutionOptions, TransactionItemRecord, TransactionItemStatus, TransactionRecord,
        TransactionStatus, TransactionType, TransferMethod,
    },
    platform::{FileSystem, RootGuard, windows},
    transaction::{
        executor::{TransactionExecutionOutput, resolve_non_colliding_target},
        journal::{JOURNAL_VERSION, JournalRecord, JournalWriter, journal_now},
    },
    utc_now_rfc3339,
};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tracing::{info, warn};
use uuid::Uuid;

/// Kind of conflict detected during Undo preflight verification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum UndoConflictKind {
    /// A newer active transaction exists for the same root (LIFO enforced, AMB-11).
    LifoViolation,
    /// Moved file/folder is no longer present at `actual_target_path`.
    MissingTarget,
    /// A different file/folder now occupies the original `source_path`.
    SourceOccupied,
    /// Target file's hash or size changed after the organize transaction.
    ModifiedAfterMove,
}

/// Single conflict entry surfaced to the user before executing Undo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UndoConflict {
    /// Item sequence index (0 for transaction-level LIFO violation).
    pub seq_order: u32,
    /// Kind of conflict.
    pub kind: UndoConflictKind,
    /// Affected path.
    pub path: String,
    /// Human-readable conflict description.
    pub message: String,
}

/// Conflict resolution policy explicitly selected by the user before Undo runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum UndoConflictPolicy {
    /// Do nothing if any conflict exists (safe default).
    #[default]
    Abort,
    /// Restore non-conflicting items and safely skip conflicting items.
    SkipConflicts,
    /// On `SourceOccupied`, restore using a safe alternate name (`stem (1).ext`).
    RenameOnConflict,
}

/// Result of inspecting whether a transaction can be safely undone.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UndoPreflight {
    /// Target transaction ID.
    pub transaction_id: String,
    /// True when zero conflicts exist and Undo can run cleanly.
    pub eligible: bool,
    /// True when blocked specifically by a newer active transaction on the same root (AMB-11).
    pub lifo_blocked: bool,
    /// Number of items ready to be restored.
    pub restorable_count: u64,
    /// Detailed list of detected conflicts.
    pub conflicts: Vec<UndoConflict>,
}

/// Checks LIFO order, target existence, source collision, and content modification before Undo.
#[must_use]
pub fn check_undo_eligibility(
    tx: &TransactionRecord,
    items: &[TransactionItemRecord],
    has_newer_active_tx: bool,
    fs: &dyn FileSystem,
) -> UndoPreflight {
    let mut conflicts = Vec::new();
    let mut restorable_count: u64 = 0;

    if tx.status != TransactionStatus::Completed
        && tx.status != TransactionStatus::PartialFailed
        && tx.status != TransactionStatus::Cancelled
    {
        conflicts.push(UndoConflict {
            seq_order: 0,
            kind: UndoConflictKind::LifoViolation,
            path: tx.root_path.clone(),
            message: format!(
                "transaction status '{}' cannot be undone",
                tx.status.as_db_str()
            ),
        });
        return UndoPreflight {
            transaction_id: tx.id.clone(),
            eligible: false,
            lifo_blocked: false,
            restorable_count: 0,
            conflicts,
        };
    }

    if has_newer_active_tx {
        conflicts.push(UndoConflict {
            seq_order: 0,
            kind: UndoConflictKind::LifoViolation,
            path: tx.root_path.clone(),
            message: "newer completed transaction exists for this root — undo newest first (LIFO)"
                .to_string(),
        });
    }

    for item in items {
        if item.status != TransactionItemStatus::Moved {
            continue;
        }
        match item.op_type.as_str() {
            "MOVE_FILE" | "MOVE_DIR" => {
                let Some(actual_dst_str) = item.actual_target_path.as_deref() else {
                    continue;
                };
                let dst = Path::new(actual_dst_str);
                let src = Path::new(&item.source_path);

                if !fs.exists(dst) {
                    conflicts.push(UndoConflict {
                        seq_order: item.seq_order,
                        kind: UndoConflictKind::MissingTarget,
                        path: actual_dst_str.to_string(),
                        message: "moved item is missing from destination".to_string(),
                    });
                    continue;
                }

                if fs.exists(src) {
                    conflicts.push(UndoConflict {
                        seq_order: item.seq_order,
                        kind: UndoConflictKind::SourceOccupied,
                        path: item.source_path.clone(),
                        message: "original path is now occupied by another item".to_string(),
                    });
                }

                if item.op_type == "MOVE_FILE" {
                    if let Some(expected_hash) =
                        item.hash_after.as_deref().or(item.hash_before.as_deref())
                    {
                        match fs.hash_file(dst) {
                            Ok(cur_hash) if cur_hash != expected_hash => {
                                conflicts.push(UndoConflict {
                                    seq_order: item.seq_order,
                                    kind: UndoConflictKind::ModifiedAfterMove,
                                    path: actual_dst_str.to_string(),
                                    message: "file content hash changed after organize".to_string(),
                                });
                            }
                            Err(_) => {
                                conflicts.push(UndoConflict {
                                    seq_order: item.seq_order,
                                    kind: UndoConflictKind::ModifiedAfterMove,
                                    path: actual_dst_str.to_string(),
                                    message: "could not verify file hash before undo".to_string(),
                                });
                            }
                            Ok(_) => {}
                        }
                    } else if let Ok(meta) = fs.symlink_metadata(dst)
                        && meta.size_bytes != item.size_bytes
                    {
                        conflicts.push(UndoConflict {
                            seq_order: item.seq_order,
                            kind: UndoConflictKind::ModifiedAfterMove,
                            path: actual_dst_str.to_string(),
                            message: format!(
                                "file size changed after organize ({} -> {} bytes)",
                                item.size_bytes, meta.size_bytes
                            ),
                        });
                    }
                }

                restorable_count += 1;
            }
            "REMOVE_EMPTY_DIR" | "CREATE_DIR" => {
                restorable_count += 1;
            }
            _ => {}
        }
    }

    UndoPreflight {
        transaction_id: tx.id.clone(),
        eligible: conflicts.is_empty(),
        lifo_blocked: has_newer_active_tx,
        restorable_count,
        conflicts,
    }
}

/// Reverses a completed transaction (or partial/cancelled transaction during rollback)
/// in strict reverse sequence order, logging its own durable NDJSON journal.
///
/// # Errors
/// Returns [`CoreError::UndoConflict`] when `policy == UndoConflictPolicy::Abort` and conflicts
/// exist, or [`CoreError::Transaction`] / [`CoreError::PathOutsideRoot`] on integrity failures.
#[allow(clippy::too_many_arguments)]
pub fn execute_reverse_transaction(
    job_id: &str,
    tx_type: TransactionType,
    target_tx: &TransactionRecord,
    target_items: &[TransactionItemRecord],
    has_newer_active_tx: bool,
    policy: UndoConflictPolicy,
    options: &ExecutionOptions,
    fs: &dyn FileSystem,
    cancel: &CancelToken,
    progress: &dyn ProgressSink,
) -> Result<TransactionExecutionOutput, CoreError> {
    let guard = RootGuard::new(Path::new(&target_tx.root_path))?;

    if tx_type == TransactionType::Undo {
        let preflight = check_undo_eligibility(target_tx, target_items, has_newer_active_tx, fs);
        if preflight.lifo_blocked {
            return Err(CoreError::UndoConflict {
                tx_id: target_tx.id.clone(),
                reason:
                    "newer completed transaction exists for this root — undo newest first (LIFO)"
                        .to_string(),
            });
        }
        if !preflight.eligible && policy == UndoConflictPolicy::Abort {
            return Err(CoreError::UndoConflict {
                tx_id: target_tx.id.clone(),
                reason: format!(
                    "{} conflict(s) detected during undo preflight",
                    preflight.conflicts.len()
                ),
            });
        }
    }

    let mut moved_items: Vec<&TransactionItemRecord> = target_items
        .iter()
        .filter(|i| i.status == TransactionItemStatus::Moved)
        .collect();
    // Strict reverse order:
    // 1) recreate removed empty dirs -> 2) restore moved files/dirs -> 3) remove created dirs if empty.
    moved_items.sort_by_key(|a| std::cmp::Reverse(a.seq_order));

    let undo_tx_id = format!("tx_{}", Uuid::now_v7());
    let started_at = utc_now_rfc3339();
    let total_items = moved_items.len() as u64;

    let mut journal = JournalWriter::create(&options.journal_dir, &undo_tx_id)?;
    let journal_path = journal.path().display().to_string();

    journal.append_synced(&JournalRecord::TxHeader {
        v: JOURNAL_VERSION,
        tx_id: undo_tx_id.clone(),
        plan_id: target_tx.plan_id.clone(),
        plan_hash: None,
        root_path: guard.display_root().display().to_string(),
        tx_type: tx_type.as_db_str().to_string(),
        integrity_mode: format!("{:?}", options.integrity_mode),
        total_items,
        ts: journal_now(),
    })?;

    info!(%undo_tx_id, parent_tx = %target_tx.id, ?tx_type, total_items, "starting reverse transaction");

    let mut results = Vec::with_capacity(moved_items.len());
    let mut succeeded: u64 = 0;
    let mut failed: u64 = 0;
    let mut skipped: u64 = 0;
    let mut cancelled = false;
    let mut fatal_error: Option<String> = None;

    for (idx, orig) in moved_items.iter().enumerate() {
        if cancel.is_cancelled() {
            cancelled = true;
            break;
        }

        let seq = (idx + 1) as u32;
        let rec_id = format!("ti_{}", Uuid::now_v7());
        let mut rec = TransactionItemRecord {
            id: rec_id.clone(),
            transaction_id: undo_tx_id.clone(),
            seq_order: seq,
            op_type: format!("REVERSE_{}", orig.op_type),
            transfer_method: orig.transfer_method,
            source_path: orig
                .actual_target_path
                .clone()
                .unwrap_or_else(|| orig.planned_target_path.clone()),
            planned_target_path: orig.source_path.clone(),
            actual_target_path: None,
            size_bytes: orig.size_bytes,
            hash_before: orig.hash_after.clone(),
            hash_after: None,
            file_id_before: None,
            status: TransactionItemStatus::Pending,
            error_code: None,
            error_message: None,
            updated_at: utc_now_rfc3339(),
        };

        let op_res = match orig.op_type.as_str() {
            "REMOVE_EMPTY_DIR" => {
                // Recreate previously removed empty directory before restoring its children.
                let dir_path = guard.validate_new_target(Path::new(&orig.source_path))?;
                rec.transfer_method = Some(TransferMethod::Mkdir);
                rec.actual_target_path = Some(orig.source_path.clone());
                journal.append_synced(&JournalRecord::ItemIntent {
                    seq,
                    item_id: rec_id.clone(),
                    actual_target: orig.source_path.clone(),
                    method: TransferMethod::Mkdir,
                    file_id: None,
                    hash_before: None,
                    ts: journal_now(),
                })?;
                if fs.exists(&dir_path) {
                    Ok(ReverseOutcome::Skipped(
                        "directory already exists".to_string(),
                    ))
                } else {
                    fs.create_dir_all(&dir_path).map(|()| ReverseOutcome::Done)
                }
            }
            "CREATE_DIR" => {
                // Only remove folders we created if they are still completely empty.
                let target_str = orig
                    .actual_target_path
                    .as_deref()
                    .unwrap_or(&orig.planned_target_path);
                let dir_path = guard.validate_new_target(Path::new(target_str))?;
                rec.transfer_method = Some(TransferMethod::Rmdir);
                journal.append_synced(&JournalRecord::ItemIntent {
                    seq,
                    item_id: rec_id.clone(),
                    actual_target: String::new(),
                    method: TransferMethod::Rmdir,
                    file_id: None,
                    hash_before: None,
                    ts: journal_now(),
                })?;
                match fs.remove_empty_dir_strict(&dir_path)? {
                    true => Ok(ReverseOutcome::Done),
                    false => Ok(ReverseOutcome::Skipped(
                        "created folder is not empty (user files preserved)".to_string(),
                    )),
                }
            }
            "MOVE_FILE" | "MOVE_DIR" => {
                reverse_move(&guard, orig, &mut rec, seq, policy, &mut journal, fs)
            }
            _ => Ok(ReverseOutcome::Skipped("no reversal needed".to_string())),
        };

        rec.updated_at = utc_now_rfc3339();
        match op_res {
            Ok(ReverseOutcome::Done) => {
                succeeded += 1;
                rec.status = if tx_type == TransactionType::Undo {
                    TransactionItemStatus::Undone
                } else {
                    TransactionItemStatus::RolledBack
                };
                let _ = journal.append_synced(&JournalRecord::ItemDone {
                    seq,
                    item_id: rec.id.clone(),
                    actual_target: rec.actual_target_path.clone().unwrap_or_default(),
                    hash_after: rec.hash_after.clone(),
                    ts: journal_now(),
                });
            }
            Ok(ReverseOutcome::Skipped(reason)) => {
                skipped += 1;
                rec.status = TransactionItemStatus::Skipped;
                rec.error_message = Some(reason.clone());
                let _ = journal.append_synced(&JournalRecord::ItemSkipped {
                    seq,
                    item_id: rec.id.clone(),
                    reason,
                    ts: journal_now(),
                });
            }
            Err(err) => {
                failed += 1;
                let code = err.code().to_string();
                let msg = err.to_string();
                rec.status = TransactionItemStatus::Failed;
                rec.error_code = Some(code.clone());
                rec.error_message = Some(msg.clone());
                let _ = journal.append_synced(&JournalRecord::ItemFailed {
                    seq,
                    item_id: rec.id.clone(),
                    error_code: code,
                    error_message: msg.clone(),
                    ts: journal_now(),
                });
                warn!(%undo_tx_id, seq, error = %msg, "reverse transaction item failed");
                if err.is_fatal() {
                    fatal_error = Some(msg);
                    results.push(rec);
                    break;
                }
            }
        }

        results.push(rec);

        let done = idx as u64 + 1;
        progress.on_progress(ProgressEvent {
            job_id: job_id.to_string(),
            phase: JobPhase::Undoing,
            current: done,
            total: total_items,
            percent: if total_items == 0 {
                100.0
            } else {
                (done as f32 / total_items as f32) * 100.0
            },
            message: format!("Reversing {done}/{total_items}"),
            current_item: Some(orig.source_path.clone()),
        });
    }

    let status = if cancelled {
        let _ = journal.append_synced(&JournalRecord::TxCancelled {
            tx_id: undo_tx_id.clone(),
            succeeded,
            remaining: total_items.saturating_sub(succeeded + skipped + failed),
            ts: journal_now(),
        });
        TransactionStatus::Cancelled
    } else if let Some(ref reason) = fatal_error {
        let _ = journal.append_synced(&JournalRecord::TxFailed {
            tx_id: undo_tx_id.clone(),
            reason: reason.clone(),
            ts: journal_now(),
        });
        TransactionStatus::PartialFailed
    } else {
        journal.append_synced(&JournalRecord::TxCommitted {
            tx_id: undo_tx_id.clone(),
            succeeded,
            failed,
            skipped,
            ts: journal_now(),
        })?;
        TransactionStatus::Completed
    };

    Ok(TransactionExecutionOutput {
        transaction: TransactionRecord {
            id: undo_tx_id,
            plan_id: target_tx.plan_id.clone(),
            root_path: guard.display_root().display().to_string(),
            tx_type,
            parent_tx_id: Some(target_tx.id.clone()),
            journal_path,
            status,
            integrity_mode: options.integrity_mode,
            total_items,
            succeeded_items: succeeded,
            failed_items: failed,
            skipped_items: skipped,
            rollback_eligible: false,
            started_at,
            completed_at: Some(utc_now_rfc3339()),
            error_summary: fatal_error,
        },
        items: results,
    })
}

enum ReverseOutcome {
    Done,
    Skipped(String),
}

fn reverse_move(
    guard: &RootGuard,
    orig: &TransactionItemRecord,
    rec: &mut TransactionItemRecord,
    seq: u32,
    policy: UndoConflictPolicy,
    journal: &mut JournalWriter,
    fs: &dyn FileSystem,
) -> Result<ReverseOutcome, CoreError> {
    let cur_str = orig
        .actual_target_path
        .as_deref()
        .unwrap_or(&orig.planned_target_path);
    let cur_path = guard.validate_new_target(Path::new(cur_str))?;
    let restore_base = guard.validate_new_target(Path::new(&orig.source_path))?;

    if !fs.exists(&cur_path) {
        return match policy {
            UndoConflictPolicy::SkipConflicts | UndoConflictPolicy::RenameOnConflict => Ok(
                ReverseOutcome::Skipped("moved item no longer exists".to_string()),
            ),
            UndoConflictPolicy::Abort => Err(CoreError::UndoConflict {
                tx_id: orig.transaction_id.clone(),
                reason: format!("missing target '{cur_str}'"),
            }),
        };
    }

    // Ensure parent directory exists before moving back.
    if let Some(parent) = restore_base.parent()
        && !fs.exists(parent)
    {
        fs.create_dir_all(parent)?;
    }

    let final_restore: PathBuf = if fs.exists(&restore_base) {
        match policy {
            UndoConflictPolicy::Abort => {
                return Err(CoreError::UndoConflict {
                    tx_id: orig.transaction_id.clone(),
                    reason: format!("original path occupied: '{}'", orig.source_path),
                });
            }
            UndoConflictPolicy::SkipConflicts => {
                return Ok(ReverseOutcome::Skipped(
                    "original path occupied by another item".to_string(),
                ));
            }
            UndoConflictPolicy::RenameOnConflict => {
                resolve_non_colliding_target(&restore_base, fs)?
            }
        }
    } else {
        restore_base
    };

    let restore_display = windows::strip_extended_prefix(&final_restore)
        .display()
        .to_string();
    rec.actual_target_path = Some(restore_display.clone());

    journal.append_synced(&JournalRecord::ItemIntent {
        seq,
        item_id: rec.id.clone(),
        actual_target: restore_display,
        method: TransferMethod::RenameAtomic,
        file_id: None,
        hash_before: orig.hash_after.clone(),
        ts: journal_now(),
    })?;

    fs.rename_no_replace(&cur_path, &final_restore)?;
    Ok(ReverseOutcome::Done)
}
