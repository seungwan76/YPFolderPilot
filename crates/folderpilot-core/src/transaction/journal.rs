//! Append-only external NDJSON Transaction Journal with per-record `fsync`
//! and torn-write tolerant parsing (`docs/transaction-and-recovery.md` §3).

use crate::{error::CoreError, models::TransferMethod, utc_now_rfc3339};
use serde::{Deserialize, Serialize};
use std::{
    fs::{File, OpenOptions},
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
};

/// Current NDJSON journal format version.
pub const JOURNAL_VERSION: u32 = 1;

/// Single line-delimited journal record persisted outside the organized root directory.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum JournalRecord {
    /// Written first before any file system operation begins.
    TxHeader {
        /// Format version.
        v: u32,
        /// Transaction ID.
        tx_id: String,
        /// Associated plan ID.
        plan_id: Option<String>,
        /// Verified plan hash.
        plan_hash: Option<String>,
        /// Canonical root display path.
        root_path: String,
        /// Transaction kind (`ORGANIZE` / `UNDO` / `ROLLBACK`).
        tx_type: String,
        /// Integrity mode string.
        integrity_mode: String,
        /// Total scheduled operations.
        total_items: u64,
        /// UTC RFC 3339 timestamp.
        ts: String,
    },
    /// Snapshot of each planned operation recorded before execution starts.
    PlanItem {
        /// Sequence index (`1..=N`).
        seq: u32,
        /// Transaction item ID.
        item_id: String,
        /// Operation kind (`CREATE_DIR` / `MOVE_FILE` / `MOVE_DIR` / `REMOVE_EMPTY_DIR`).
        op: String,
        /// Absolute source path.
        src: String,
        /// Planned absolute target path.
        planned_target: String,
        /// File size in bytes.
        size: u64,
        /// UTC RFC 3339 timestamp.
        ts: String,
    },
    /// Flushed immediately BEFORE mutating the file system for an item.
    ItemIntent {
        /// Sequence index.
        seq: u32,
        /// Transaction item ID.
        item_id: String,
        /// Actual resolved target path (including collision suffix if any).
        actual_target: String,
        /// Transfer mechanism selected.
        method: TransferMethod,
        /// OS file index before mutation.
        file_id: Option<String>,
        /// Optional BLAKE3 digest captured before mutation.
        hash_before: Option<String>,
        /// UTC RFC 3339 timestamp.
        ts: String,
    },
    /// Cross-volume temporary copy started.
    ItemCopying {
        /// Sequence index.
        seq: u32,
        /// Transaction item ID.
        item_id: String,
        /// Temporary file path (`<target>.fp_tmp_<tx>`).
        temp_path: String,
        /// UTC RFC 3339 timestamp.
        ts: String,
    },
    /// Cross-volume copy verified via BLAKE3 and promoted before deleting source.
    ItemCopiedVerified {
        /// Sequence index.
        seq: u32,
        /// Transaction item ID.
        item_id: String,
        /// Promoted target path.
        actual_target: String,
        /// Verified BLAKE3 digest.
        hash_after: String,
        /// UTC RFC 3339 timestamp.
        ts: String,
    },
    /// Item completed cleanly.
    ItemDone {
        /// Sequence index.
        seq: u32,
        /// Transaction item ID.
        item_id: String,
        /// Final actual target path.
        actual_target: String,
        /// Optional verified BLAKE3 digest after mutation.
        hash_after: Option<String>,
        /// UTC RFC 3339 timestamp.
        ts: String,
    },
    /// Item skipped safely without data modification.
    ItemSkipped {
        /// Sequence index.
        seq: u32,
        /// Transaction item ID.
        item_id: String,
        /// Reason skipped.
        reason: String,
        /// UTC RFC 3339 timestamp.
        ts: String,
    },
    /// Item failed.
    ItemFailed {
        /// Sequence index.
        seq: u32,
        /// Transaction item ID.
        item_id: String,
        /// Stable error code.
        error_code: String,
        /// Error explanation.
        error_message: String,
        /// UTC RFC 3339 timestamp.
        ts: String,
    },
    /// Terminal record: transaction completed cleanly.
    TxCommitted {
        /// Transaction ID.
        tx_id: String,
        /// Succeeded item count.
        succeeded: u64,
        /// Failed item count.
        failed: u64,
        /// Skipped item count.
        skipped: u64,
        /// UTC RFC 3339 timestamp.
        ts: String,
    },
    /// Terminal record: transaction stopped cleanly after user cancellation.
    TxCancelled {
        /// Transaction ID.
        tx_id: String,
        /// Succeeded item count before cancel.
        succeeded: u64,
        /// Remaining pending items.
        remaining: u64,
        /// UTC RFC 3339 timestamp.
        ts: String,
    },
    /// Terminal record: transaction aborted due to a fatal error.
    TxFailed {
        /// Transaction ID.
        tx_id: String,
        /// Error summary.
        reason: String,
        /// UTC RFC 3339 timestamp.
        ts: String,
    },
    /// Terminal record: interrupted transaction resolved via rollback or undo.
    TxRolledBack {
        /// Transaction ID.
        tx_id: String,
        /// Associated rollback/undo transaction ID.
        resolver_tx_id: String,
        /// UTC RFC 3339 timestamp.
        ts: String,
    },
}

/// Append-only durable writer flushing every journal line via `sync_all()`.
pub struct JournalWriter {
    path: PathBuf,
    file: File,
    tx_id: String,
}

impl JournalWriter {
    /// Creates a new journal file under `journal_dir/<tx_id>.ndjson`.
    ///
    /// # Errors
    /// Returns [`CoreError::Transaction`] if the directory or file cannot be created.
    pub fn create(journal_dir: &Path, tx_id: &str) -> Result<Self, CoreError> {
        std::fs::create_dir_all(journal_dir).map_err(|e| CoreError::Transaction {
            tx_id: tx_id.to_string(),
            reason: format!("failed to create journal directory: {e}"),
        })?;

        let path = journal_dir.join(format!("{tx_id}.ndjson"));
        let file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&path)
            .map_err(|e| CoreError::Transaction {
                tx_id: tx_id.to_string(),
                reason: format!("failed to create journal file: {e}"),
            })?;

        Ok(Self {
            path,
            file,
            tx_id: tx_id.to_string(),
        })
    }

    /// Opens an existing journal file for appending (e.g. marking recovery resolved).
    ///
    /// If the previous crash left a torn trailing line without a newline terminator,
    /// writes a leading `\n` so the newly appended record never concatenates onto it.
    ///
    /// # Errors
    /// Returns [`CoreError::Transaction`] if the file cannot be opened.
    pub fn open_append(path: &Path, tx_id: &str) -> Result<Self, CoreError> {
        use std::io::{Read, Seek, SeekFrom};

        let needs_newline = File::open(path)
            .and_then(|mut f| {
                let len = f.metadata()?.len();
                if len == 0 {
                    return Ok(false);
                }
                f.seek(SeekFrom::End(-1))?;
                let mut last = [0u8; 1];
                f.read_exact(&mut last)?;
                Ok(last[0] != b'\n')
            })
            .unwrap_or(false);

        let mut file = OpenOptions::new()
            .create(false)
            .append(true)
            .open(path)
            .map_err(|e| CoreError::Transaction {
                tx_id: tx_id.to_string(),
                reason: format!("failed to open journal for append: {e}"),
            })?;

        if needs_newline {
            file.write_all(b"\n")
                .and_then(|()| file.flush())
                .map_err(|e| CoreError::Transaction {
                    tx_id: tx_id.to_string(),
                    reason: format!("failed to terminate torn journal line: {e}"),
                })?;
        }

        Ok(Self {
            path: path.to_path_buf(),
            file,
            tx_id: tx_id.to_string(),
        })
    }

    /// Returns the absolute path of this journal file.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Serializes, writes, flushes, and `fsync`s a single [`JournalRecord`].
    ///
    /// # Errors
    /// Returns [`CoreError::Transaction`] if writing or syncing fails (fatal integrity error).
    pub fn append_synced(&mut self, record: &JournalRecord) -> Result<(), CoreError> {
        let line = serde_json::to_string(record).map_err(|e| CoreError::Transaction {
            tx_id: self.tx_id.clone(),
            reason: format!("journal serialization error: {e}"),
        })?;
        self.file
            .write_all(line.as_bytes())
            .and_then(|()| self.file.write_all(b"\n"))
            .and_then(|()| self.file.flush())
            .and_then(|()| self.file.sync_all())
            .map_err(|e| CoreError::Transaction {
                tx_id: self.tx_id.clone(),
                reason: format!("journal write/fsync failed: {e}"),
            })
    }
}

/// Parsed journal contents produced by [`read_journal`].
#[derive(Debug, Clone)]
pub struct ParsedJournal {
    /// Successfully decoded records in chronological order.
    pub records: Vec<JournalRecord>,
    /// True if a trailing partial line (torn write during crash) was safely ignored.
    pub truncated_tail: bool,
}

impl ParsedJournal {
    /// Returns `true` if a terminal record (`TX_COMMITTED`, `TX_CANCELLED`, `TX_FAILED`, or `TX_ROLLED_BACK`) exists.
    #[must_use]
    pub fn is_terminated(&self) -> bool {
        self.records.iter().any(|r| {
            matches!(
                r,
                JournalRecord::TxCommitted { .. }
                    | JournalRecord::TxCancelled { .. }
                    | JournalRecord::TxFailed { .. }
                    | JournalRecord::TxRolledBack { .. }
            )
        })
    }
}

/// Reads an NDJSON journal file, tolerating a torn trailing JSON line after a crash/power loss.
///
/// # Errors
/// Returns [`CoreError::FileSystem`] if the file cannot be read, or [`CoreError::Transaction`]
/// if an interior (non-trailing) line is corrupted.
pub fn read_journal(path: &Path) -> Result<ParsedJournal, CoreError> {
    let file = File::open(path).map_err(|source| CoreError::FileSystem {
        path: path.to_path_buf(),
        source,
    })?;
    let reader = BufReader::new(file);
    let raw_lines: Vec<String> =
        reader
            .lines()
            .collect::<Result<Vec<_>, _>>()
            .map_err(|source| CoreError::FileSystem {
                path: path.to_path_buf(),
                source,
            })?;

    let non_empty: Vec<&str> = raw_lines
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();

    let mut records = Vec::with_capacity(non_empty.len());
    let mut truncated_tail = false;

    for (idx, line) in non_empty.iter().enumerate() {
        match serde_json::from_str::<JournalRecord>(line) {
            Ok(rec) => records.push(rec),
            Err(err) => {
                let is_trailing_torn = idx + 1 == non_empty.len();
                let is_torn_before_resolution = idx + 2 == non_empty.len()
                    && matches!(
                        serde_json::from_str::<JournalRecord>(non_empty[idx + 1]),
                        Ok(JournalRecord::TxRolledBack { .. })
                    );
                if is_trailing_torn || is_torn_before_resolution {
                    // Crash/power-loss torn write on the final line (optionally followed by TxRolledBack).
                    truncated_tail = true;
                } else {
                    return Err(CoreError::Transaction {
                        tx_id: path.display().to_string(),
                        reason: format!("corrupt interior journal line {}: {err}", idx + 1),
                    });
                }
            }
        }
    }

    Ok(ParsedJournal {
        records,
        truncated_tail,
    })
}

/// Helper returning current RFC 3339 UTC timestamp string for journal entries.
#[must_use]
pub fn journal_now() -> String {
    utc_now_rfc3339()
}
