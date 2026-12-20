//! SQLite repository for `transactions` and `transaction_items`.

use crate::{
    config::IntegrityMode,
    error::CoreError,
    models::{
        TransactionItemRecord, TransactionItemStatus, TransactionRecord, TransactionStatus,
        TransactionType, TransferMethod,
    },
    storage::Database,
    transaction::TransactionExecutionOutput,
};
use rusqlite::OptionalExtension;

/// SQLite-backed repository for transaction history and item-level audit logs.
pub struct TransactionRepository<'a> {
    db: &'a Database,
}

impl<'a> TransactionRepository<'a> {
    /// Creates a new repository bound to an open [`Database`].
    #[must_use]
    pub fn new(db: &'a Database) -> Self {
        Self { db }
    }

    /// Saves a transaction header and all item records atomically.
    ///
    /// # Errors
    /// Returns [`CoreError::Database`] or [`CoreError::Serialization`].
    pub fn save_execution(&self, out: &TransactionExecutionOutput) -> Result<(), CoreError> {
        let conn = self.db.connection();
        let tx = conn.unchecked_transaction()?;
        let t = &out.transaction;
        let integrity_str = serde_json::to_string(&t.integrity_mode)?
            .trim_matches('"')
            .to_string();

        tx.execute(
            "INSERT INTO transactions (
                id, plan_id, root_path, tx_type, parent_tx_id, journal_path,
                status, integrity_mode, total_items, succeeded_items, failed_items,
                skipped_items, rollback_eligible, started_at, completed_at, error_summary
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
            rusqlite::params![
                t.id,
                t.plan_id,
                t.root_path,
                t.tx_type.as_db_str(),
                t.parent_tx_id,
                t.journal_path,
                t.status.as_db_str(),
                integrity_str,
                i64::try_from(t.total_items).unwrap_or(i64::MAX),
                i64::try_from(t.succeeded_items).unwrap_or(i64::MAX),
                i64::try_from(t.failed_items).unwrap_or(i64::MAX),
                i64::try_from(t.skipped_items).unwrap_or(i64::MAX),
                i64::from(t.rollback_eligible),
                t.started_at,
                t.completed_at,
                t.error_summary,
            ],
        )?;

        {
            let mut stmt = tx.prepare_cached(
                "INSERT INTO transaction_items (
                    id, transaction_id, seq_order, op_type, transfer_method,
                    source_path, planned_target_path, actual_target_path,
                    size_bytes, hash_before, hash_after, file_id_before,
                    status, error_code, error_message, updated_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
            )?;

            for item in &out.items {
                stmt.execute(rusqlite::params![
                    item.id,
                    item.transaction_id,
                    i64::from(item.seq_order),
                    item.op_type,
                    item.transfer_method.map(TransferMethod::as_db_str),
                    item.source_path,
                    item.planned_target_path,
                    item.actual_target_path,
                    i64::try_from(item.size_bytes).unwrap_or(i64::MAX),
                    item.hash_before,
                    item.hash_after,
                    item.file_id_before,
                    item.status.as_db_str(),
                    item.error_code,
                    item.error_message,
                    item.updated_at,
                ])?;
            }
        }

        tx.commit()?;
        Ok(())
    }

    /// Loads a single transaction header by ID.
    ///
    /// # Errors
    /// Returns [`CoreError::Database`].
    pub fn get_transaction(&self, tx_id: &str) -> Result<Option<TransactionRecord>, CoreError> {
        self.db
            .connection()
            .query_row(
                "SELECT id, plan_id, root_path, tx_type, parent_tx_id, journal_path,
                        status, integrity_mode, total_items, succeeded_items, failed_items,
                        skipped_items, rollback_eligible, started_at, completed_at, error_summary
                 FROM transactions WHERE id = ?1",
                [tx_id],
                row_to_tx,
            )
            .optional()
            .map_err(CoreError::from)
    }

    /// Lists recent transactions ordered newest-first, optionally filtered by root path.
    ///
    /// # Errors
    /// Returns [`CoreError::Database`].
    pub fn list_transactions(
        &self,
        root_path: Option<&str>,
        limit: u32,
    ) -> Result<Vec<TransactionRecord>, CoreError> {
        let clamped = i64::from(limit.clamp(1, 200));
        let mut results = Vec::new();
        if let Some(root) = root_path {
            let mut stmt = self.db.connection().prepare(
                "SELECT id, plan_id, root_path, tx_type, parent_tx_id, journal_path,
                        status, integrity_mode, total_items, succeeded_items, failed_items,
                        skipped_items, rollback_eligible, started_at, completed_at, error_summary
                 FROM transactions
                 WHERE root_path = ?1
                 ORDER BY started_at DESC
                 LIMIT ?2",
            )?;
            let rows = stmt.query_map(rusqlite::params![root, clamped], row_to_tx)?;
            for row in rows {
                results.push(row?);
            }
        } else {
            let mut stmt = self.db.connection().prepare(
                "SELECT id, plan_id, root_path, tx_type, parent_tx_id, journal_path,
                        status, integrity_mode, total_items, succeeded_items, failed_items,
                        skipped_items, rollback_eligible, started_at, completed_at, error_summary
                 FROM transactions
                 ORDER BY started_at DESC
                 LIMIT ?1",
            )?;
            let rows = stmt.query_map([clamped], row_to_tx)?;
            for row in rows {
                results.push(row?);
            }
        }
        Ok(results)
    }

    /// Loads all item records belonging to a transaction ordered by `seq_order ASC`.
    ///
    /// # Errors
    /// Returns [`CoreError::Database`].
    pub fn load_items(&self, tx_id: &str) -> Result<Vec<TransactionItemRecord>, CoreError> {
        let mut stmt = self.db.connection().prepare(
            "SELECT id, transaction_id, seq_order, op_type, transfer_method,
                    source_path, planned_target_path, actual_target_path,
                    size_bytes, hash_before, hash_after, file_id_before,
                    status, error_code, error_message, updated_at
             FROM transaction_items
             WHERE transaction_id = ?1
             ORDER BY seq_order ASC",
        )?;
        let rows = stmt.query_map([tx_id], |row| {
            let method_raw: Option<String> = row.get(4)?;
            let status_raw: String = row.get(12)?;
            Ok(TransactionItemRecord {
                id: row.get(0)?,
                transaction_id: row.get(1)?,
                seq_order: u32::try_from(row.get::<_, i64>(2)?).unwrap_or(0),
                op_type: row.get(3)?,
                transfer_method: method_raw.as_deref().map(TransferMethod::from_db_str),
                source_path: row.get(5)?,
                planned_target_path: row.get(6)?,
                actual_target_path: row.get(7)?,
                size_bytes: u64::try_from(row.get::<_, i64>(8)?).unwrap_or(0),
                hash_before: row.get(9)?,
                hash_after: row.get(10)?,
                file_id_before: row.get(11)?,
                status: TransactionItemStatus::from_db_str(&status_raw),
                error_code: row.get(13)?,
                error_message: row.get(14)?,
                updated_at: row.get(15)?,
            })
        })?;
        let mut items = Vec::new();
        for row in rows {
            items.push(row?);
        }
        Ok(items)
    }

    /// Updates a transaction's status and optional `rollback_eligible` flag.
    ///
    /// # Errors
    /// Returns [`CoreError::Database`].
    pub fn update_status(
        &self,
        tx_id: &str,
        status: TransactionStatus,
        rollback_eligible: bool,
    ) -> Result<(), CoreError> {
        self.db.connection().execute(
            "UPDATE transactions SET status = ?1, rollback_eligible = ?2 WHERE id = ?3",
            rusqlite::params![status.as_db_str(), i64::from(rollback_eligible), tx_id],
        )?;
        Ok(())
    }
}

fn row_to_tx(row: &rusqlite::Row<'_>) -> rusqlite::Result<TransactionRecord> {
    let type_raw: String = row.get(3)?;
    let status_raw: String = row.get(6)?;
    let int_raw: String = row.get(7)?;
    let integrity_mode: IntegrityMode =
        serde_json::from_str(&format!("\"{int_raw}\"")).unwrap_or(IntegrityMode::Balanced);

    Ok(TransactionRecord {
        id: row.get(0)?,
        plan_id: row.get(1)?,
        root_path: row.get(2)?,
        tx_type: TransactionType::from_db_str(&type_raw),
        parent_tx_id: row.get(4)?,
        journal_path: row.get(5)?,
        status: TransactionStatus::from_db_str(&status_raw),
        integrity_mode,
        total_items: u64::try_from(row.get::<_, i64>(8)?).unwrap_or(0),
        succeeded_items: u64::try_from(row.get::<_, i64>(9)?).unwrap_or(0),
        failed_items: u64::try_from(row.get::<_, i64>(10)?).unwrap_or(0),
        skipped_items: u64::try_from(row.get::<_, i64>(11)?).unwrap_or(0),
        rollback_eligible: row.get::<_, i64>(12)? != 0,
        started_at: row.get(13)?,
        completed_at: row.get(14)?,
        error_summary: row.get(15)?,
    })
}
