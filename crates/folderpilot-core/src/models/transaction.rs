//! Transaction, journal, and execution result models (Phases 7 & 8).

use crate::config::IntegrityMode;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Category of file system transaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TransactionType {
    /// Approved organization plan execution.
    Organize,
    /// User-initiated undo of a completed transaction.
    Undo,
    /// Reversal of a failed/cancelled/interrupted transaction.
    Rollback,
}

impl TransactionType {
    /// Uppercase SQLite string.
    #[must_use]
    pub fn as_db_str(self) -> &'static str {
        match self {
            Self::Organize => "ORGANIZE",
            Self::Undo => "UNDO",
            Self::Rollback => "ROLLBACK",
        }
    }

    /// Parses uppercase SQLite string.
    #[must_use]
    pub fn from_db_str(raw: &str) -> Self {
        match raw {
            "UNDO" => Self::Undo,
            "ROLLBACK" => Self::Rollback,
            _ => Self::Organize,
        }
    }
}

/// Lifecycle state machine for a transaction (`docs/transaction-and-recovery.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TransactionStatus {
    /// Pre-flight checks and journal header staging.
    Preparing,
    /// Executing file system operations.
    Executing,
    /// All items completed cleanly (or skipped safely).
    Completed,
    /// Stopped mid-way due to a fatal integrity or I/O error.
    PartialFailed,
    /// Stopped cleanly at a safe checkpoint after user cancellation.
    Cancelled,
    /// Reversed after failure/cancellation/crash.
    RolledBack,
    /// Reversed via user-triggered Undo.
    Undone,
    /// Incomplete journal detected after unexpected termination.
    NeedsRecovery,
}

impl TransactionStatus {
    /// Uppercase SQLite string.
    #[must_use]
    pub fn as_db_str(self) -> &'static str {
        match self {
            Self::Preparing => "PREPARING",
            Self::Executing => "EXECUTING",
            Self::Completed => "COMPLETED",
            Self::PartialFailed => "PARTIAL_FAILED",
            Self::Cancelled => "CANCELLED",
            Self::RolledBack => "ROLLED_BACK",
            Self::Undone => "UNDONE",
            Self::NeedsRecovery => "NEEDS_RECOVERY",
        }
    }

    /// Parses uppercase SQLite string.
    #[must_use]
    pub fn from_db_str(raw: &str) -> Self {
        match raw {
            "PREPARING" => Self::Preparing,
            "EXECUTING" => Self::Executing,
            "COMPLETED" => Self::Completed,
            "PARTIAL_FAILED" => Self::PartialFailed,
            "CANCELLED" => Self::Cancelled,
            "ROLLED_BACK" => Self::RolledBack,
            "UNDONE" => Self::Undone,
            _ => Self::NeedsRecovery,
        }
    }
}

/// Execution mechanism used for one transaction item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TransferMethod {
    /// Same-volume atomic rename without overwrite.
    RenameAtomic,
    /// Cross-volume copy -> fsync -> BLAKE3 verify -> rename -> delete.
    CopyVerifyDelete,
    /// Directory creation.
    Mkdir,
    /// Strict empty directory removal.
    Rmdir,
}

impl TransferMethod {
    /// Uppercase SQLite string.
    #[must_use]
    pub fn as_db_str(self) -> &'static str {
        match self {
            Self::RenameAtomic => "RENAME_ATOMIC",
            Self::CopyVerifyDelete => "COPY_VERIFY_DELETE",
            Self::Mkdir => "MKDIR",
            Self::Rmdir => "RMDIR",
        }
    }

    /// Parses uppercase SQLite string.
    #[must_use]
    pub fn from_db_str(raw: &str) -> Self {
        match raw {
            "COPY_VERIFY_DELETE" => Self::CopyVerifyDelete,
            "MKDIR" => Self::Mkdir,
            "RMDIR" => Self::Rmdir,
            _ => Self::RenameAtomic,
        }
    }
}

/// Per-item execution state machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TransactionItemStatus {
    /// Not started yet.
    Pending,
    /// `INTENT_LOGGED` flushed to external NDJSON journal.
    IntentLogged,
    /// Cross-volume temp copy in progress.
    Copying,
    /// Cross-volume copy verified via BLAKE3 and promoted before source removal.
    CopiedVerified,
    /// Completed successfully.
    Moved,
    /// Failed without overwriting existing data.
    Failed,
    /// Safely skipped (e.g. non-empty dir or disabled item).
    Skipped,
    /// Reversed during rollback.
    RolledBack,
    /// Reversed during undo.
    Undone,
}

impl TransactionItemStatus {
    /// Uppercase SQLite string.
    #[must_use]
    pub fn as_db_str(self) -> &'static str {
        match self {
            Self::Pending => "PENDING",
            Self::IntentLogged => "INTENT_LOGGED",
            Self::Copying => "COPYING",
            Self::CopiedVerified => "COPIED_VERIFIED",
            Self::Moved => "MOVED",
            Self::Failed => "FAILED",
            Self::Skipped => "SKIPPED",
            Self::RolledBack => "ROLLED_BACK",
            Self::Undone => "UNDONE",
        }
    }

    /// Parses uppercase SQLite string.
    #[must_use]
    pub fn from_db_str(raw: &str) -> Self {
        match raw {
            "INTENT_LOGGED" => Self::IntentLogged,
            "COPYING" => Self::Copying,
            "COPIED_VERIFIED" => Self::CopiedVerified,
            "MOVED" => Self::Moved,
            "FAILED" => Self::Failed,
            "SKIPPED" => Self::Skipped,
            "ROLLED_BACK" => Self::RolledBack,
            "UNDONE" => Self::Undone,
            _ => Self::Pending,
        }
    }
}

/// Transaction header persisted in `transactions`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransactionRecord {
    /// Unique transaction ID (`tx_<uuidv7>`).
    pub id: String,
    /// Associated organization plan ID (`None` for undo/rollback if not linked).
    pub plan_id: Option<String>,
    /// Canonical display root path.
    pub root_path: String,
    /// Transaction category.
    pub tx_type: TransactionType,
    /// Target transaction ID when `tx_type` is `Undo` or `Rollback`.
    pub parent_tx_id: Option<String>,
    /// Absolute path to external NDJSON journal file.
    pub journal_path: String,
    /// Current lifecycle status.
    pub status: TransactionStatus,
    /// Integrity mode used during execution.
    pub integrity_mode: IntegrityMode,
    /// Total items scheduled.
    pub total_items: u64,
    /// Count of succeeded items.
    pub succeeded_items: u64,
    /// Count of failed items.
    pub failed_items: u64,
    /// Count of skipped items.
    pub skipped_items: u64,
    /// True if this transaction can be rolled back or undone.
    pub rollback_eligible: bool,
    /// Start timestamp (RFC 3339 UTC).
    pub started_at: String,
    /// Completion timestamp (RFC 3339 UTC).
    pub completed_at: Option<String>,
    /// Optional concise failure summary.
    pub error_summary: Option<String>,
}

/// Single operation entry persisted in `transaction_items`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransactionItemRecord {
    /// Unique row ID (`ti_<uuidv7>`).
    pub id: String,
    /// Owning transaction ID.
    pub transaction_id: String,
    /// Execution order (`1..=N`).
    pub seq_order: u32,
    /// Operation type (`CREATE_DIR`, `MOVE_FILE`, `MOVE_DIR`, `REMOVE_EMPTY_DIR`).
    pub op_type: String,
    /// Transfer mechanism used.
    pub transfer_method: Option<TransferMethod>,
    /// Absolute display source path.
    pub source_path: String,
    /// Planned absolute display target path.
    pub planned_target_path: String,
    /// Actual absolute display target path (may carry `(1)` suffix on collision).
    pub actual_target_path: Option<String>,
    /// File size in bytes.
    pub size_bytes: u64,
    /// BLAKE3 digest captured before move (required for cross-volume and `paranoid` mode).
    pub hash_before: Option<String>,
    /// BLAKE3 digest verified after move/copy.
    pub hash_after: Option<String>,
    /// OS file index captured before move.
    pub file_id_before: Option<String>,
    /// Per-item outcome status.
    pub status: TransactionItemStatus,
    /// Optional machine-readable error code.
    pub error_code: Option<String>,
    /// Optional error explanation.
    pub error_message: Option<String>,
    /// Last update timestamp (RFC 3339 UTC).
    pub updated_at: String,
}

/// Configuration options controlling safe transaction execution.
#[derive(Debug, Clone)]
pub struct ExecutionOptions {
    /// Verification strictness (`Balanced` default, `Paranoid` option).
    pub integrity_mode: IntegrityMode,
    /// External directory outside the root where NDJSON journal files are stored.
    pub journal_dir: PathBuf,
    /// Minimum free bytes required on the same volume before executing (default: 16 MB).
    pub min_same_volume_free_bytes: u64,
    /// Overhead buffer bytes added to cross-volume space checks (default: 64 MB).
    pub cross_volume_overhead_bytes: u64,
    /// Retry backoff schedule for transient `FileLocked` sharing violations.
    pub lock_retry_delays_ms: Vec<u64>,
}

impl ExecutionOptions {
    /// Creates default execution options storing journals under `journal_dir`.
    #[must_use]
    pub fn new(journal_dir: PathBuf, integrity_mode: IntegrityMode) -> Self {
        Self {
            integrity_mode,
            journal_dir,
            min_same_volume_free_bytes: 16 * 1024 * 1024,
            cross_volume_overhead_bytes: 64 * 1024 * 1024,
            lock_retry_delays_ms: vec![100, 300, 800],
        }
    }
}
