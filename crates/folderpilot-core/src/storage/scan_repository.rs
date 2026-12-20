//! SQLite repository for persisting and paginating scan sessions and file metadata.

use crate::{
    config::{MoveUnitMode, RerunMode},
    error::CoreError,
    models::{
        EntryType, FileAttributes, MoveUnitRole, PagedResult, ScanItemFilter, ScanSession,
        ScanSessionStatus, ScanStatus, ScannedItem,
    },
    scanner::ScanOutput,
    storage::Database,
};
use rusqlite::{OptionalExtension, params_from_iter, types::Value};

/// SQLite-backed repository for `scan_sessions` and `file_metadata`.
pub struct ScanRepository<'a> {
    db: &'a Database,
}

impl<'a> ScanRepository<'a> {
    /// Creates a new repository bound to an open [`Database`].
    #[must_use]
    pub fn new(db: &'a Database) -> Self {
        Self { db }
    }

    /// Saves a completed (or cancelled) [`ScanOutput`] atomically inside one SQLite transaction.
    ///
    /// # Errors
    /// Returns [`CoreError::Database`] or [`CoreError::Serialization`] on storage errors.
    pub fn save_scan_output(&self, output: &ScanOutput) -> Result<(), CoreError> {
        let conn = self.db.connection();
        let tx = conn.unchecked_transaction()?;
        let s = &output.session;

        tx.execute(
            "INSERT INTO scan_sessions (
                id, root_path, volume_id, move_unit_mode, rerun_mode, status,
                total_files, total_dirs, total_bytes, warning_count, error_count,
                started_at, completed_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            rusqlite::params![
                s.id,
                s.root_path,
                s.volume_id,
                enum_to_str(&s.move_unit_mode)?,
                enum_to_str(&s.rerun_mode)?,
                s.status.as_db_str(),
                i64::try_from(s.total_files).unwrap_or(i64::MAX),
                i64::try_from(s.total_dirs).unwrap_or(i64::MAX),
                i64::try_from(s.total_bytes).unwrap_or(i64::MAX),
                i64::try_from(s.warning_count).unwrap_or(i64::MAX),
                i64::try_from(s.error_count).unwrap_or(i64::MAX),
                s.started_at,
                s.completed_at,
            ],
        )?;

        {
            let mut stmt = tx.prepare_cached(
                "INSERT INTO file_metadata (
                    id, session_id, parent_item_id, relative_path, absolute_path,
                    name, extension, entry_type, move_unit_role, size_bytes, depth,
                    created_at, modified_at, attributes_json, file_id,
                    scan_status, extraction_status, note
                ) VALUES (
                    ?1, ?2, ?3, ?4, ?5,
                    ?6, ?7, ?8, ?9, ?10, ?11,
                    ?12, ?13, ?14, ?15,
                    ?16, ?17, ?18
                )",
            )?;

            for item in &output.items {
                let attrs_json = serde_json::to_string(&item.attributes)?;
                stmt.execute(rusqlite::params![
                    item.id,
                    item.session_id,
                    item.parent_item_id,
                    item.relative_path,
                    item.absolute_path,
                    item.name,
                    item.extension,
                    item.entry_type.as_db_str(),
                    item.move_unit_role.as_db_str(),
                    i64::try_from(item.size_bytes).unwrap_or(i64::MAX),
                    i64::from(item.depth),
                    item.created_at,
                    item.modified_at,
                    attrs_json,
                    item.file_id,
                    item.scan_status.as_db_str(),
                    item.extraction_status,
                    item.note,
                ])?;
            }
        }

        tx.commit()?;
        Ok(())
    }

    /// Fetches a single scan session by ID.
    ///
    /// # Errors
    /// Returns [`CoreError::Database`] or [`CoreError::Serialization`].
    pub fn get_session(&self, session_id: &str) -> Result<Option<ScanSession>, CoreError> {
        self.db
            .connection()
            .query_row(
                "SELECT id, root_path, volume_id, move_unit_mode, rerun_mode, status,
                        total_files, total_dirs, total_bytes, warning_count, error_count,
                        started_at, completed_at
                 FROM scan_sessions WHERE id = ?1",
                [session_id],
                row_to_session,
            )
            .optional()
            .map_err(CoreError::from)
    }

    /// Lists recent scan sessions, optionally filtered by root path.
    ///
    /// # Errors
    /// Returns [`CoreError::Database`] or [`CoreError::Serialization`].
    pub fn list_sessions(
        &self,
        root_path: Option<&str>,
        limit: u32,
    ) -> Result<Vec<ScanSession>, CoreError> {
        let clamped = i64::from(limit.clamp(1, 200));
        let conn = self.db.connection();
        let mut sessions = Vec::new();

        if let Some(root) = root_path {
            let mut stmt = conn.prepare(
                "SELECT id, root_path, volume_id, move_unit_mode, rerun_mode, status,
                        total_files, total_dirs, total_bytes, warning_count, error_count,
                        started_at, completed_at
                 FROM scan_sessions
                 WHERE root_path = ?1
                 ORDER BY started_at DESC
                 LIMIT ?2",
            )?;
            let rows = stmt.query_map(rusqlite::params![root, clamped], row_to_session)?;
            for row in rows {
                sessions.push(row?);
            }
        } else {
            let mut stmt = conn.prepare(
                "SELECT id, root_path, volume_id, move_unit_mode, rerun_mode, status,
                        total_files, total_dirs, total_bytes, warning_count, error_count,
                        started_at, completed_at
                 FROM scan_sessions
                 ORDER BY started_at DESC
                 LIMIT ?1",
            )?;
            let rows = stmt.query_map([clamped], row_to_session)?;
            for row in rows {
                sessions.push(row?);
            }
        }

        Ok(sessions)
    }

    /// Loads all scanned items for a session ordered deterministically by `relative_path`.
    ///
    /// # Errors
    /// Returns [`CoreError::Database`].
    pub fn load_all_items(&self, session_id: &str) -> Result<Vec<ScannedItem>, CoreError> {
        let mut stmt = self.db.connection().prepare(
            "SELECT id, session_id, parent_item_id, relative_path, absolute_path,
                    name, extension, entry_type, move_unit_role, size_bytes, depth,
                    created_at, modified_at, attributes_json, file_id,
                    scan_status, extraction_status, note
             FROM file_metadata
             WHERE session_id = ?1
             ORDER BY relative_path ASC",
        )?;
        let rows = stmt.query_map([session_id], row_to_item)?;
        let mut items = Vec::new();
        for row in rows {
            items.push(row?);
        }
        Ok(items)
    }

    /// Queries paginated file/directory items belonging to a scan session.
    ///
    /// # Errors
    /// Returns [`CoreError::Database`] or [`CoreError::Serialization`].
    pub fn query_items(
        &self,
        session_id: &str,
        page: u32,
        page_size: u32,
        filter: Option<&ScanItemFilter>,
    ) -> Result<PagedResult<ScannedItem>, CoreError> {
        let safe_page = page.max(1);
        let safe_size = page_size.clamp(1, 500);
        let offset = u64::from(safe_page - 1) * u64::from(safe_size);

        let mut clauses: Vec<String> = vec!["session_id = ?".to_string()];
        let mut bind_values: Vec<Value> = vec![Value::Text(session_id.to_string())];

        if let Some(f) = filter {
            if let Some(search) = &f.search {
                let trimmed = search.trim();
                if !trimmed.is_empty() {
                    let pattern = format!("%{}%", trimmed.to_lowercase());
                    clauses.push("(LOWER(name) LIKE ? OR LOWER(relative_path) LIKE ?)".to_string());
                    bind_values.push(Value::Text(pattern.clone()));
                    bind_values.push(Value::Text(pattern));
                }
            }
            if let Some(et) = f.entry_type {
                clauses.push("entry_type = ?".to_string());
                bind_values.push(Value::Text(et.as_db_str().to_string()));
            }
            if let Some(role) = f.move_unit_role {
                clauses.push("move_unit_role = ?".to_string());
                bind_values.push(Value::Text(role.as_db_str().to_string()));
            }
            if let Some(st) = f.scan_status {
                clauses.push("scan_status = ?".to_string());
                bind_values.push(Value::Text(st.as_db_str().to_string()));
            }
            if let Some(parent) = &f.parent_item_id {
                if parent.is_empty() || parent == "__ROOT__" {
                    clauses.push("parent_item_id IS NULL".to_string());
                } else {
                    clauses.push("parent_item_id = ?".to_string());
                    bind_values.push(Value::Text(parent.clone()));
                }
            }
            if let Some(max_depth) = f.max_depth {
                clauses.push("depth <= ?".to_string());
                bind_values.push(Value::Integer(i64::from(max_depth)));
            }
        }

        let where_sql = clauses.join(" AND ");
        let count_sql = format!("SELECT COUNT(*) FROM file_metadata WHERE {where_sql}");
        let total: i64 = self.db.connection().query_row(
            &count_sql,
            params_from_iter(bind_values.iter().cloned()),
            |row| row.get(0),
        )?;

        let mut query_values = bind_values;
        query_values.push(Value::Integer(i64::from(safe_size)));
        query_values.push(Value::Integer(i64::try_from(offset).unwrap_or(0)));

        let select_sql = format!(
            "SELECT id, session_id, parent_item_id, relative_path, absolute_path,
                    name, extension, entry_type, move_unit_role, size_bytes, depth,
                    created_at, modified_at, attributes_json, file_id,
                    scan_status, extraction_status, note
             FROM file_metadata
             WHERE {where_sql}
             ORDER BY CASE WHEN entry_type = 'DIR' THEN 0 ELSE 1 END, LOWER(relative_path) ASC
             LIMIT ? OFFSET ?"
        );

        let mut stmt = self.db.connection().prepare(&select_sql)?;
        let rows = stmt.query_map(params_from_iter(query_values), row_to_item)?;
        let mut items = Vec::new();
        for row in rows {
            items.push(row?);
        }

        Ok(PagedResult {
            items,
            total: u64::try_from(total).unwrap_or(0),
            page: safe_page,
            page_size: safe_size,
        })
    }
}

fn enum_to_str<T: serde::Serialize>(value: &T) -> Result<String, CoreError> {
    let raw = serde_json::to_string(value)?;
    Ok(raw.trim_matches('"').to_string())
}

fn row_to_session(row: &rusqlite::Row<'_>) -> rusqlite::Result<ScanSession> {
    let move_unit_raw: String = row.get(3)?;
    let rerun_raw: String = row.get(4)?;
    let status_raw: String = row.get(5)?;

    let move_unit_mode: MoveUnitMode =
        serde_json::from_str(&format!("\"{move_unit_raw}\"")).unwrap_or(MoveUnitMode::SmartUnit);
    let rerun_mode: RerunMode =
        serde_json::from_str(&format!("\"{rerun_raw}\"")).unwrap_or(RerunMode::Incremental);

    Ok(ScanSession {
        id: row.get(0)?,
        root_path: row.get(1)?,
        volume_id: row.get(2)?,
        move_unit_mode,
        rerun_mode,
        status: ScanSessionStatus::from_db_str(&status_raw),
        total_files: u64::try_from(row.get::<_, i64>(6)?).unwrap_or(0),
        total_dirs: u64::try_from(row.get::<_, i64>(7)?).unwrap_or(0),
        total_bytes: u64::try_from(row.get::<_, i64>(8)?).unwrap_or(0),
        warning_count: u64::try_from(row.get::<_, i64>(9)?).unwrap_or(0),
        error_count: u64::try_from(row.get::<_, i64>(10)?).unwrap_or(0),
        started_at: row.get(11)?,
        completed_at: row.get(12)?,
    })
}

fn row_to_item(row: &rusqlite::Row<'_>) -> rusqlite::Result<ScannedItem> {
    let entry_type_raw: String = row.get(7)?;
    let role_raw: String = row.get(8)?;
    let attrs_raw: Option<String> = row.get(13)?;
    let scan_status_raw: String = row.get(15)?;

    let attributes: FileAttributes = attrs_raw
        .as_deref()
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or_default();

    Ok(ScannedItem {
        id: row.get(0)?,
        session_id: row.get(1)?,
        parent_item_id: row.get(2)?,
        relative_path: row.get(3)?,
        absolute_path: row.get(4)?,
        name: row.get(5)?,
        extension: row.get(6)?,
        entry_type: EntryType::from_db_str(&entry_type_raw),
        move_unit_role: MoveUnitRole::from_db_str(&role_raw),
        size_bytes: u64::try_from(row.get::<_, i64>(9)?).unwrap_or(0),
        depth: u32::try_from(row.get::<_, i64>(10)?).unwrap_or(0),
        created_at: row.get(11)?,
        modified_at: row.get(12)?,
        attributes,
        file_id: row.get(14)?,
        scan_status: ScanStatus::from_db_str(&scan_status_raw),
        extraction_status: row.get(16)?,
        note: row.get(17)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        cancel::CancelToken, config::AppSettings, events::NoopProgressSink, models::ScanOptions,
        platform::LocalFileSystem, scanner::scan_directory,
    };

    #[test]
    fn saves_and_paginates_scan_results() -> Result<(), Box<dyn std::error::Error>> {
        let temp = tempfile::tempdir()?;
        std::fs::create_dir_all(temp.path().join("docs"))?;
        std::fs::write(temp.path().join("docs/alpha.md"), b"alpha")?;
        std::fs::write(temp.path().join("docs/beta.txt"), b"beta")?;
        std::fs::write(temp.path().join("top.pdf"), b"pdf")?;

        let settings = AppSettings::default();
        let options = ScanOptions {
            move_unit_mode: settings.move_unit_mode,
            rerun_mode: settings.rerun_mode,
            reclassify_resources_on_rerun: settings.reclassify_resources_on_rerun,
            include_hidden: false,
            exclude_patterns: vec![],
        };

        let out = scan_directory(
            "job_repo",
            temp.path(),
            &options,
            &LocalFileSystem,
            &CancelToken::new(),
            &NoopProgressSink,
        )?;

        let db = Database::open_in_memory()?;
        let repo = ScanRepository::new(&db);
        repo.save_scan_output(&out)?;

        let loaded = repo.get_session(&out.session.id)?;
        assert_eq!(loaded.map(|s| s.total_files), Some(3));

        let page1 = repo.query_items(&out.session.id, 1, 2, None)?;
        assert_eq!(page1.total, 4);
        assert_eq!(page1.items.len(), 2);

        let filter = ScanItemFilter {
            search: Some("alpha".to_string()),
            ..Default::default()
        };
        let filtered = repo.query_items(&out.session.id, 1, 50, Some(&filter))?;
        assert_eq!(filtered.total, 1);
        assert_eq!(filtered.items[0].name, "alpha.md");
        Ok(())
    }
}
