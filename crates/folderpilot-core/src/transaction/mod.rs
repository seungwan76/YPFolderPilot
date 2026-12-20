//! Transaction journal, safe execution, rollback, undo, and crash recovery (Phases 7 & 8).

pub mod executor;
pub mod journal;
pub mod recovery;
pub mod rollback;
pub mod undo;

pub use executor::{TransactionExecutionOutput, execute_approved_plan};
pub use journal::{
    JOURNAL_VERSION, JournalRecord, JournalWriter, ParsedJournal, journal_now, read_journal,
};
pub use recovery::{
    PendingRecovery, RecoveryItemDiagnosis, RecoveryItemState, cleanup_verified_temp_files,
    mark_journal_resolved, scan_pending_recoveries,
};
pub use rollback::rollback_transaction;
pub use undo::{
    UndoConflict, UndoConflictKind, UndoConflictPolicy, UndoPreflight, check_undo_eligibility,
    execute_reverse_transaction,
};
