//! Domain error types for `folderpilot-core`.

use std::path::PathBuf;
use thiserror::Error;

/// Unified error type returned by the FolderPilot core engine.
#[derive(Debug, Error)]
pub enum CoreError {
    /// General file system I/O error.
    #[error("file system error at '{path}': {source}")]
    FileSystem {
        /// Affected path.
        path: PathBuf,
        /// Underlying OS error.
        #[source]
        source: std::io::Error,
    },

    /// Security boundary violation: attempted to escape the selected root directory.
    #[error("path '{attempted}' is outside the selected root directory '{root}'")]
    PathOutsideRoot {
        /// Attempted target path.
        attempted: PathBuf,
        /// Allowed root directory boundary.
        root: PathBuf,
    },

    /// Insufficient permissions to access a path.
    #[error("permission denied: '{path}'")]
    PermissionDenied {
        /// Affected path.
        path: PathBuf,
    },

    /// File is currently locked by another process.
    #[error("file is locked by another process: '{path}'")]
    FileLocked {
        /// Affected path.
        path: PathBuf,
    },

    /// File format is not supported for content extraction.
    #[error("unsupported format '{extension}' for file '{path}'")]
    UnsupportedFormat {
        /// Affected file path.
        path: PathBuf,
        /// File extension.
        extension: String,
    },

    /// Content extraction failed for a file.
    #[error("extraction failed for '{path}': {reason}")]
    Extraction {
        /// Affected file path.
        path: PathBuf,
        /// Human-readable reason.
        reason: String,
    },

    /// Topic classification failed.
    #[error("classification error: {reason}")]
    Classification {
        /// Error detail.
        reason: String,
    },

    /// Previewed organization plan no longer matches the file system state.
    #[error("organization plan '{plan_id}' is stale: {reason}")]
    PlanStale {
        /// Plan identifier.
        plan_id: String,
        /// Explanation of drift.
        reason: String,
    },

    /// Transaction integrity or execution failure.
    #[error("transaction error ({tx_id}): {reason}")]
    Transaction {
        /// Transaction identifier.
        tx_id: String,
        /// Error detail.
        reason: String,
    },

    /// Rollback failed while reversing a transaction item.
    #[error("rollback error ({tx_id}, item {item_id}): {reason}")]
    Rollback {
        /// Transaction identifier.
        tx_id: String,
        /// Transaction item identifier.
        item_id: String,
        /// Error detail.
        reason: String,
    },

    /// Undo cannot proceed safely due to conflicts.
    #[error("undo conflict detected for transaction '{tx_id}': {reason}")]
    UndoConflict {
        /// Transaction identifier.
        tx_id: String,
        /// Conflict summary.
        reason: String,
    },

    /// Configuration or validation error.
    #[error("invalid configuration: {reason}")]
    InvalidConfig {
        /// Validation detail.
        reason: String,
    },

    /// SQLite database or migration error.
    #[error("database error: {0}")]
    Database(#[from] rusqlite::Error),

    /// JSON serialization/deserialization error.
    #[error("serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    /// Operation was cancelled cleanly via [`crate::cancel::CancelToken`].
    #[error("operation cancelled")]
    Cancelled,
}

impl CoreError {
    /// Returns a stable machine-readable error code for IPC and logging.
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::FileSystem { .. } => "FS_ERROR",
            Self::PathOutsideRoot { .. } => "PATH_OUTSIDE_ROOT",
            Self::PermissionDenied { .. } => "PERMISSION_DENIED",
            Self::FileLocked { .. } => "FILE_LOCKED",
            Self::UnsupportedFormat { .. } => "UNSUPPORTED_FORMAT",
            Self::Extraction { .. } => "EXTRACTION_ERROR",
            Self::Classification { .. } => "CLASSIFICATION_ERROR",
            Self::PlanStale { .. } => "PLAN_STALE",
            Self::Transaction { .. } => "TRANSACTION_ERROR",
            Self::Rollback { .. } => "ROLLBACK_ERROR",
            Self::UndoConflict { .. } => "UNDO_CONFLICT",
            Self::InvalidConfig { .. } => "INVALID_CONFIG",
            Self::Database(_) => "DATABASE_ERROR",
            Self::Serialization(_) => "SERIALIZATION_ERROR",
            Self::Cancelled => "CANCELLED",
        }
    }

    /// Returns whether this error compromises safety/integrity and must abort the job.
    #[must_use]
    pub fn is_fatal(&self) -> bool {
        matches!(
            self,
            Self::PathOutsideRoot { .. }
                | Self::PlanStale { .. }
                | Self::Transaction { .. }
                | Self::Database(_)
                | Self::Cancelled
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_codes_and_fatality_are_consistent() {
        let boundary = CoreError::PathOutsideRoot {
            attempted: PathBuf::from("C:\\Windows"),
            root: PathBuf::from("C:\\Users\\Demo"),
        };
        assert_eq!(boundary.code(), "PATH_OUTSIDE_ROOT");
        assert!(boundary.is_fatal());

        let extract = CoreError::Extraction {
            path: PathBuf::from("corrupt.pdf"),
            reason: "invalid header".to_string(),
        };
        assert_eq!(extract.code(), "EXTRACTION_ERROR");
        assert!(!extract.is_fatal());
    }
}
