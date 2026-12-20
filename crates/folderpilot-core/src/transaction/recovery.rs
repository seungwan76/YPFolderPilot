//! Startup crash-recovery scanner implementing the decision table in
//! `docs/transaction-and-recovery.md` §7.

use crate::{
    error::CoreError,
    platform::FileSystem,
    transaction::journal::{JournalRecord, JournalWriter, journal_now, read_journal},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

/// Classification of one interrupted item after cross-checking journal against disk state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RecoveryItemState {
    /// Crashed before mutation started — source intact, target absent.
    NotMoved,
    /// Atomic rename succeeded before `ITEM_DONE` flushed — target exists, source absent.
    MovedUnlogged,
    /// Cross-volume copy interrupted — leftover `.fp_tmp_` file can be deleted safely.
    TempLeftover,
    /// Copy promoted before deleting source AND BLAKE3 matches — safe to resume or rollback.
    DuplicateVerified,
    /// Source AND target both exist with differing hashes — MUST NOT auto-delete!
    ManualConflict,
    /// Neither source nor target exists — alert user immediately, no auto action.
    DataMissing,
    /// Completed normally before interruption.
    CompletedItem,
}

/// Recovery analysis for a single journaled operation.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecoveryItemDiagnosis {
    /// Sequence index.
    pub seq: u32,
    /// Item ID.
    pub item_id: String,
    /// Operation type.
    pub op_type: String,
    /// Original source path.
    pub source_path: String,
    /// Actual/planned target path.
    pub target_path: String,
    /// Leftover temporary copy path when applicable.
    pub temp_path: Option<String>,
    /// Diagnosed state per the crash-recovery decision table.
    pub state: RecoveryItemState,
    /// Recommended human-readable message.
    pub detail: String,
}

/// Unterminated transaction journal detected on startup.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingRecovery {
    /// Transaction ID recorded in the journal header.
    pub tx_id: String,
    /// Root directory path.
    pub root_path: String,
    /// Absolute path to the unterminated NDJSON journal.
    pub journal_path: String,
    /// True if a torn trailing JSON line was ignored during parsing.
    pub truncated_tail: bool,
    /// True if any item requires manual review (never auto-resolved).
    pub has_manual_conflict: bool,
    /// Per-item diagnoses.
    pub items: Vec<RecoveryItemDiagnosis>,
}

/// Scans `journal_dir` for unterminated `*.ndjson` transaction journals and diagnoses disk state.
#[must_use]
pub fn scan_pending_recoveries(journal_dir: &Path, fs: &dyn FileSystem) -> Vec<PendingRecovery> {
    let Ok(entries) = std::fs::read_dir(journal_dir) else {
        return Vec::new();
    };

    let mut paths: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "ndjson"))
        .collect();
    paths.sort();

    let mut pending = Vec::new();
    for path in paths {
        let Ok(parsed) = read_journal(&path) else {
            continue;
        };
        if parsed.is_terminated() {
            continue;
        }
        if let Some(diag) = diagnose_journal(&path, &parsed.records, parsed.truncated_tail, fs) {
            pending.push(diag);
        }
    }
    pending
}

fn diagnose_journal(
    journal_path: &Path,
    records: &[JournalRecord],
    truncated_tail: bool,
    fs: &dyn FileSystem,
) -> Option<PendingRecovery> {
    let mut tx_id = None;
    let mut root_path = None;

    struct Tracked {
        seq: u32,
        item_id: String,
        op_type: String,
        src: String,
        target: String,
        temp: Option<String>,
        phase: &'static str,
    }

    let mut tracked: BTreeMap<u32, Tracked> = BTreeMap::new();

    for rec in records {
        match rec {
            JournalRecord::TxHeader {
                tx_id: id,
                root_path: root,
                ..
            } => {
                tx_id = Some(id.clone());
                root_path = Some(root.clone());
            }
            JournalRecord::PlanItem {
                seq,
                item_id,
                op,
                src,
                planned_target,
                ..
            } => {
                tracked.insert(
                    *seq,
                    Tracked {
                        seq: *seq,
                        item_id: item_id.clone(),
                        op_type: op.clone(),
                        src: src.clone(),
                        target: planned_target.clone(),
                        temp: None,
                        phase: "PLANNED",
                    },
                );
            }
            JournalRecord::ItemIntent {
                seq, actual_target, ..
            } => {
                if let Some(t) = tracked.get_mut(seq) {
                    if !actual_target.is_empty() {
                        t.target = actual_target.clone();
                    }
                    t.phase = "INTENT_LOGGED";
                }
            }
            JournalRecord::ItemCopying { seq, temp_path, .. } => {
                if let Some(t) = tracked.get_mut(seq) {
                    t.temp = Some(temp_path.clone());
                    t.phase = "COPYING";
                }
            }
            JournalRecord::ItemCopiedVerified {
                seq, actual_target, ..
            } => {
                if let Some(t) = tracked.get_mut(seq) {
                    t.target = actual_target.clone();
                    t.temp = None;
                    t.phase = "COPIED_VERIFIED";
                }
            }
            JournalRecord::ItemDone {
                seq, actual_target, ..
            } => {
                if let Some(t) = tracked.get_mut(seq) {
                    if !actual_target.is_empty() {
                        t.target = actual_target.clone();
                    }
                    t.phase = "ITEM_DONE";
                }
            }
            JournalRecord::ItemSkipped { seq, .. } | JournalRecord::ItemFailed { seq, .. } => {
                tracked.remove(seq);
            }
            _ => {}
        }
    }

    let tx_id = tx_id?;
    let root_path = root_path?;
    let mut items = Vec::new();
    let mut has_manual_conflict = false;

    for t in tracked.into_values() {
        if t.phase == "PLANNED" || t.op_type == "CREATE_DIR" || t.op_type == "REMOVE_EMPTY_DIR" {
            continue;
        }

        let src_exists = !t.src.is_empty() && fs.exists(Path::new(&t.src));
        let dst_exists = !t.target.is_empty() && fs.exists(Path::new(&t.target));
        let tmp_exists = t.temp.as_deref().is_some_and(|p| fs.exists(Path::new(p)));

        let (state, detail) = match (t.phase, src_exists, dst_exists, tmp_exists) {
            ("ITEM_DONE", _, true, _) => (
                RecoveryItemState::CompletedItem,
                "completed cleanly before interruption".to_string(),
            ),
            ("INTENT_LOGGED", true, false, false) => (
                RecoveryItemState::NotMoved,
                "interrupted before move started — source intact".to_string(),
            ),
            ("INTENT_LOGGED", false, true, false) => (
                RecoveryItemState::MovedUnlogged,
                "rename succeeded before journal commit".to_string(),
            ),
            ("INTENT_LOGGED" | "COPYING", true, false, true) => (
                RecoveryItemState::TempLeftover,
                "cross-volume copy interrupted — temp file can be cleaned safely".to_string(),
            ),
            ("COPYING" | "COPIED_VERIFIED", true, true, _) => {
                let h_src = fs.hash_file(Path::new(&t.src)).ok();
                let h_dst = fs.hash_file(Path::new(&t.target)).ok();
                match (h_src, h_dst) {
                    (Some(a), Some(b)) if a == b => (
                        RecoveryItemState::DuplicateVerified,
                        "source and destination match (BLAKE3 verified)".to_string(),
                    ),
                    _ => {
                        has_manual_conflict = true;
                        (
                            RecoveryItemState::ManualConflict,
                            "source and destination differ — manual review required".to_string(),
                        )
                    }
                }
            }
            (_, false, false, _) => {
                has_manual_conflict = true;
                (
                    RecoveryItemState::DataMissing,
                    "both source and destination are missing — manual investigation required"
                        .to_string(),
                )
            }
            _ => (
                RecoveryItemState::NotMoved,
                "no automated action required".to_string(),
            ),
        };

        items.push(RecoveryItemDiagnosis {
            seq: t.seq,
            item_id: t.item_id,
            op_type: t.op_type,
            source_path: t.src,
            target_path: t.target,
            temp_path: if tmp_exists { t.temp } else { None },
            state,
            detail,
        });
    }

    Some(PendingRecovery {
        tx_id,
        root_path,
        journal_path: journal_path.display().to_string(),
        truncated_tail,
        has_manual_conflict,
        items,
    })
}

/// Cleans leftover `.fp_tmp_` files ONLY for items diagnosed as [`RecoveryItemState::TempLeftover`]
/// where the original source file is confirmed intact.
///
/// # Errors
/// Returns [`CoreError::Transaction`] if appending the audit marker fails.
pub fn cleanup_verified_temp_files(
    recovery: &PendingRecovery,
    fs: &dyn FileSystem,
) -> Result<u64, CoreError> {
    let mut cleaned: u64 = 0;
    for item in &recovery.items {
        if item.state == RecoveryItemState::TempLeftover
            && let Some(tmp) = item.temp_path.as_deref()
            && fs.exists(Path::new(&item.source_path))
            && fs.remove_file(Path::new(tmp)).is_ok()
        {
            cleaned += 1;
        }
    }
    Ok(cleaned)
}

/// Marks an unterminated journal as resolved in its append-only audit log.
///
/// # Errors
/// Returns [`CoreError::Transaction`] if writing/syncing the journal fails.
pub fn mark_journal_resolved(
    journal_path: &Path,
    tx_id: &str,
    resolver_tx_id: &str,
) -> Result<(), CoreError> {
    let mut writer = JournalWriter::open_append(journal_path, tx_id)?;
    writer.append_synced(&JournalRecord::TxRolledBack {
        tx_id: tx_id.to_string(),
        resolver_tx_id: resolver_tx_id.to_string(),
        ts: journal_now(),
    })
}
