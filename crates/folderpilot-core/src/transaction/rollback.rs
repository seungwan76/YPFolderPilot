//! Rollback helper reversing partially completed, failed, or cancelled transactions.

use crate::{
    cancel::CancelToken,
    error::CoreError,
    events::ProgressSink,
    models::{ExecutionOptions, TransactionItemRecord, TransactionRecord, TransactionType},
    platform::FileSystem,
    transaction::{
        executor::TransactionExecutionOutput,
        undo::{UndoConflictPolicy, execute_reverse_transaction},
    },
};

/// Safely reverses already-executed items of a failed, cancelled, or interrupted transaction.
///
/// Uses [`UndoConflictPolicy::SkipConflicts`] so unexpected new user files are never overwritten.
///
/// # Errors
/// Returns [`CoreError::PathOutsideRoot`] or [`CoreError::Transaction`] on integrity failures.
pub fn rollback_transaction(
    job_id: &str,
    target_tx: &TransactionRecord,
    target_items: &[TransactionItemRecord],
    options: &ExecutionOptions,
    fs: &dyn FileSystem,
    cancel: &CancelToken,
    progress: &dyn ProgressSink,
) -> Result<TransactionExecutionOutput, CoreError> {
    execute_reverse_transaction(
        job_id,
        TransactionType::Rollback,
        target_tx,
        target_items,
        false,
        UndoConflictPolicy::SkipConflicts,
        options,
        fs,
        cancel,
        progress,
    )
}
