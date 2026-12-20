//! SQLite connection setup and versioned schema migrations.

use crate::{error::CoreError, utc_now_rfc3339};
use rusqlite::Connection;
use std::path::Path;
use tracing::info;

const INITIAL_SCHEMA_VERSION: i64 = 1;
const SCAN_NOTE_SCHEMA_VERSION: i64 = 2;

const MIGRATION_V1_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS schema_migrations (
    version     INTEGER PRIMARY KEY,
    applied_at  TEXT NOT NULL,
    description TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS settings (
    key         TEXT PRIMARY KEY,
    value_json  TEXT NOT NULL,
    updated_at  TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS scan_sessions (
    id              TEXT PRIMARY KEY,
    root_path       TEXT NOT NULL,
    volume_id       TEXT,
    move_unit_mode  TEXT NOT NULL,
    rerun_mode      TEXT NOT NULL,
    status          TEXT NOT NULL,
    total_files     INTEGER NOT NULL DEFAULT 0,
    total_dirs      INTEGER NOT NULL DEFAULT 0,
    total_bytes     INTEGER NOT NULL DEFAULT 0,
    warning_count   INTEGER NOT NULL DEFAULT 0,
    error_count     INTEGER NOT NULL DEFAULT 0,
    started_at      TEXT NOT NULL,
    completed_at    TEXT
);
CREATE INDEX IF NOT EXISTS idx_scan_sessions_root
    ON scan_sessions(root_path, started_at DESC);

CREATE TABLE IF NOT EXISTS file_metadata (
    id                  TEXT PRIMARY KEY,
    session_id          TEXT NOT NULL REFERENCES scan_sessions(id) ON DELETE CASCADE,
    parent_item_id      TEXT,
    relative_path       TEXT NOT NULL,
    absolute_path       TEXT NOT NULL,
    name                TEXT NOT NULL,
    extension           TEXT,
    entry_type          TEXT NOT NULL,
    move_unit_role      TEXT NOT NULL,
    size_bytes          INTEGER NOT NULL DEFAULT 0,
    depth               INTEGER NOT NULL,
    created_at          TEXT,
    modified_at         TEXT,
    attributes_json     TEXT,
    file_id             TEXT,
    blake3_hash         TEXT,
    partial_fingerprint TEXT,
    scan_status         TEXT NOT NULL,
    extraction_status   TEXT NOT NULL DEFAULT 'PENDING',
    extracted_char_len  INTEGER NOT NULL DEFAULT 0,
    extraction_error    TEXT,
    UNIQUE(session_id, relative_path)
);
CREATE INDEX IF NOT EXISTS idx_file_meta_session_role
    ON file_metadata(session_id, move_unit_role);
CREATE INDEX IF NOT EXISTS idx_file_meta_session_ext
    ON file_metadata(session_id, extension);

CREATE TABLE IF NOT EXISTS extraction_cache (
    cache_key           TEXT PRIMARY KEY,
    blake3_hash         TEXT,
    extractor_version   TEXT NOT NULL,
    extraction_status   TEXT NOT NULL,
    extracted_keywords  TEXT,
    summary_hash        TEXT,
    updated_at          TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS classification_results (
    id                  TEXT PRIMARY KEY,
    session_id          TEXT NOT NULL REFERENCES scan_sessions(id) ON DELETE CASCADE,
    file_meta_id        TEXT NOT NULL REFERENCES file_metadata(id) ON DELETE CASCADE,
    topic_key           TEXT,
    topic_label         TEXT,
    confidence_score    REAL NOT NULL,
    confidence_tier     TEXT NOT NULL,
    classifier_source   TEXT NOT NULL,
    evidence_json       TEXT NOT NULL,
    classified_at       TEXT NOT NULL,
    UNIQUE(session_id, file_meta_id)
);
CREATE INDEX IF NOT EXISTS idx_class_session_topic
    ON classification_results(session_id, topic_key);

CREATE TABLE IF NOT EXISTS organization_plans (
    id                  TEXT PRIMARY KEY,
    session_id          TEXT NOT NULL REFERENCES scan_sessions(id) ON DELETE CASCADE,
    root_path           TEXT NOT NULL,
    plan_hash           TEXT NOT NULL,
    status              TEXT NOT NULL,
    topic_count         INTEGER NOT NULL DEFAULT 0,
    move_count          INTEGER NOT NULL DEFAULT 0,
    resources_count     INTEGER NOT NULL DEFAULT 0,
    empty_dir_rm_count  INTEGER NOT NULL DEFAULT 0,
    warning_count       INTEGER NOT NULL DEFAULT 0,
    created_at          TEXT NOT NULL,
    approved_at         TEXT
);

CREATE TABLE IF NOT EXISTS plan_items (
    id                  TEXT PRIMARY KEY,
    plan_id             TEXT NOT NULL REFERENCES organization_plans(id) ON DELETE CASCADE,
    file_meta_id        TEXT,
    seq_order           INTEGER NOT NULL,
    op_type             TEXT NOT NULL,
    source_rel_path     TEXT NOT NULL,
    target_rel_path     TEXT NOT NULL,
    topic_folder        TEXT,
    confidence_tier     TEXT,
    user_override       INTEGER NOT NULL DEFAULT 0,
    enabled             INTEGER NOT NULL DEFAULT 1,
    collision_strategy  TEXT NOT NULL,
    warning_code        TEXT,
    warning_message     TEXT
);
CREATE INDEX IF NOT EXISTS idx_plan_items_plan_seq
    ON plan_items(plan_id, seq_order);

CREATE TABLE IF NOT EXISTS transactions (
    id                  TEXT PRIMARY KEY,
    plan_id             TEXT REFERENCES organization_plans(id),
    root_path           TEXT NOT NULL,
    tx_type             TEXT NOT NULL,
    parent_tx_id        TEXT REFERENCES transactions(id),
    journal_path        TEXT NOT NULL,
    status              TEXT NOT NULL,
    integrity_mode      TEXT NOT NULL,
    total_items         INTEGER NOT NULL,
    succeeded_items     INTEGER NOT NULL DEFAULT 0,
    failed_items        INTEGER NOT NULL DEFAULT 0,
    skipped_items       INTEGER NOT NULL DEFAULT 0,
    rollback_eligible   INTEGER NOT NULL DEFAULT 0,
    started_at          TEXT NOT NULL,
    completed_at        TEXT,
    error_summary       TEXT
);
CREATE INDEX IF NOT EXISTS idx_tx_root_started
    ON transactions(root_path, started_at DESC);
CREATE INDEX IF NOT EXISTS idx_tx_status
    ON transactions(status);

CREATE TABLE IF NOT EXISTS transaction_items (
    id                  TEXT PRIMARY KEY,
    transaction_id      TEXT NOT NULL REFERENCES transactions(id) ON DELETE CASCADE,
    seq_order           INTEGER NOT NULL,
    op_type             TEXT NOT NULL,
    transfer_method     TEXT,
    source_path         TEXT NOT NULL,
    planned_target_path TEXT NOT NULL,
    actual_target_path  TEXT,
    size_bytes          INTEGER NOT NULL DEFAULT 0,
    hash_before         TEXT,
    hash_after          TEXT,
    file_id_before      TEXT,
    status              TEXT NOT NULL,
    error_code          TEXT,
    error_message       TEXT,
    updated_at          TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_tx_items_tx_seq
    ON transaction_items(transaction_id, seq_order);
"#;

/// Local SQLite database wrapper managing WAL mode and schema migrations.
pub struct Database {
    conn: Connection,
}

impl Database {
    /// Opens (or creates) a SQLite database at `path` and runs pending migrations.
    ///
    /// # Errors
    /// Returns [`CoreError::FileSystem`] if the parent directory cannot be created,
    /// or [`CoreError::Database`] if SQLite initialization or migration fails.
    pub fn open(path: &Path) -> Result<Self, CoreError> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent).map_err(|source| CoreError::FileSystem {
                path: parent.to_path_buf(),
                source,
            })?;
        }

        let conn = Connection::open(path)?;
        let mut db = Self { conn };
        db.configure_pragmas(true)?;
        db.migrate()?;
        Ok(db)
    }

    /// Opens an in-memory SQLite database (primarily for tests) and runs migrations.
    ///
    /// # Errors
    /// Returns [`CoreError::Database`] if initialization or migration fails.
    pub fn open_in_memory() -> Result<Self, CoreError> {
        let conn = Connection::open_in_memory()?;
        let mut db = Self { conn };
        db.configure_pragmas(false)?;
        db.migrate()?;
        Ok(db)
    }

    /// Exposes a shared reference to the underlying SQLite connection for repositories.
    #[must_use]
    pub fn connection(&self) -> &Connection {
        &self.conn
    }

    /// Returns the highest applied schema migration version.
    ///
    /// # Errors
    /// Returns [`CoreError::Database`] if the query fails.
    pub fn schema_version(&self) -> Result<i64, CoreError> {
        let version: i64 = self.conn.query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
            [],
            |row| row.get(0),
        )?;
        Ok(version)
    }

    fn configure_pragmas(&self, enable_wal: bool) -> Result<(), CoreError> {
        if enable_wal {
            self.conn.pragma_update(None, "journal_mode", "WAL")?;
            self.conn.pragma_update(None, "synchronous", "FULL")?;
        }
        self.conn.pragma_update(None, "foreign_keys", "ON")?;
        self.conn.pragma_update(None, "busy_timeout", 5000)?;
        self.conn.pragma_update(None, "temp_store", "MEMORY")?;
        Ok(())
    }

    fn migrate(&mut self) -> Result<(), CoreError> {
        self.conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS schema_migrations (
                version     INTEGER PRIMARY KEY,
                applied_at  TEXT NOT NULL,
                description TEXT NOT NULL
            );",
        )?;

        let current = self.schema_version()?;
        if current < INITIAL_SCHEMA_VERSION {
            let tx = self.conn.transaction()?;
            tx.execute_batch(MIGRATION_V1_SQL)?;
            tx.execute(
                "INSERT INTO schema_migrations (version, applied_at, description) VALUES (?1, ?2, ?3)",
                rusqlite::params![
                    INITIAL_SCHEMA_VERSION,
                    utc_now_rfc3339(),
                    "Initial FolderPilot schema (settings, scan, extraction_cache, classification, plans, transactions)"
                ],
            )?;
            tx.commit()?;
            info!(
                version = INITIAL_SCHEMA_VERSION,
                "applied SQLite schema migration"
            );
        }

        if current < SCAN_NOTE_SCHEMA_VERSION {
            let tx = self.conn.transaction()?;
            tx.execute_batch("ALTER TABLE file_metadata ADD COLUMN note TEXT;")?;
            tx.execute(
                "INSERT INTO schema_migrations (version, applied_at, description) VALUES (?1, ?2, ?3)",
                rusqlite::params![
                    SCAN_NOTE_SCHEMA_VERSION,
                    utc_now_rfc3339(),
                    "Add optional note column to file_metadata for project-marker and exclusion reasons"
                ],
            )?;
            tx.commit()?;
            info!(
                version = SCAN_NOTE_SCHEMA_VERSION,
                "applied SQLite schema migration"
            );
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migration_is_idempotent_on_disk() -> Result<(), Box<dyn std::error::Error>> {
        let temp = tempfile::tempdir()?;
        let db_path = temp.path().join("nested").join("folderpilot.db");

        {
            let db = Database::open(&db_path)?;
            assert_eq!(db.schema_version()?, 2);

            let table_count: i64 = db.connection().query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'",
                [],
                |row| row.get(0),
            )?;
            // 9 domain tables + schema_migrations = 10
            assert_eq!(table_count, 10);
        }

        // Re-opening must not re-apply or fail
        let reopened = Database::open(&db_path)?;
        assert_eq!(reopened.schema_version()?, 2);
        Ok(())
    }
}
