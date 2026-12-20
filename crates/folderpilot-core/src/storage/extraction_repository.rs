//! SQLite repository for `extraction_cache` and updating `file_metadata` extraction states.
//!
//! Privacy rule (`docs/database.md`): full extracted document text is never persisted.
//! Only status, character length, summary hash, and compact keyword summary JSON are stored.

use crate::{
    error::CoreError,
    extractor::{EXTRACTOR_VERSION, ExtractionStatus, ItemExtraction},
    models::ScannedItem,
    storage::Database,
    utc_now_rfc3339,
};
use rusqlite::OptionalExtension;

/// Cached extraction summary retrieved from `extraction_cache`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CachedExtraction {
    /// Extraction outcome status.
    pub status: ExtractionStatus,
    /// Optional compact JSON array of top extracted keywords.
    pub extracted_keywords_json: Option<String>,
    /// BLAKE3 hex hash of extracted text summary.
    pub summary_hash: Option<String>,
}

/// SQLite-backed repository for extraction caching and metadata status updates.
pub struct ExtractionRepository<'a> {
    db: &'a Database,
}

impl<'a> ExtractionRepository<'a> {
    /// Creates a new repository bound to an open [`Database`].
    #[must_use]
    pub fn new(db: &'a Database) -> Self {
        Self { db }
    }

    /// Computes a deterministic cache key from path, size, and modification time.
    #[must_use]
    pub fn cache_key(item: &ScannedItem) -> String {
        let mtime = item.modified_at.as_deref().unwrap_or("");
        format!("{}|{}|{mtime}", item.absolute_path, item.size_bytes)
    }

    /// Looks up a valid cached entry matching the current [`EXTRACTOR_VERSION`].
    ///
    /// # Errors
    /// Returns [`CoreError::Database`] on SQLite failures.
    pub fn get_cached(&self, cache_key: &str) -> Result<Option<CachedExtraction>, CoreError> {
        let row: Option<(String, Option<String>, Option<String>)> = self
            .db
            .connection()
            .query_row(
                "SELECT extraction_status, extracted_keywords, summary_hash
                 FROM extraction_cache
                 WHERE cache_key = ?1 AND extractor_version = ?2",
                rusqlite::params![cache_key, EXTRACTOR_VERSION],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;

        Ok(
            row.map(|(status, keywords, summary_hash)| CachedExtraction {
                status: ExtractionStatus::from_db_str(&status),
                extracted_keywords_json: keywords,
                summary_hash,
            }),
        )
    }

    /// Inserts or updates a cache entry and updates `file_metadata` rows in one transaction.
    ///
    /// # Errors
    /// Returns [`CoreError::Database`] on SQLite failures.
    pub fn save_batch(
        &self,
        items: &[(ScannedItem, ItemExtraction, Option<String>)],
    ) -> Result<(), CoreError> {
        let now = utc_now_rfc3339();
        let conn = self.db.connection();
        let tx = conn.unchecked_transaction()?;

        {
            let mut cache_stmt = tx.prepare_cached(
                "INSERT INTO extraction_cache (
                    cache_key, blake3_hash, extractor_version, extraction_status,
                    extracted_keywords, summary_hash, updated_at
                ) VALUES (?1, NULL, ?2, ?3, ?4, ?5, ?6)
                ON CONFLICT(cache_key) DO UPDATE SET
                    extractor_version = excluded.extractor_version,
                    extraction_status = excluded.extraction_status,
                    extracted_keywords = excluded.extracted_keywords,
                    summary_hash = excluded.summary_hash,
                    updated_at = excluded.updated_at",
            )?;

            let mut meta_stmt = tx.prepare_cached(
                "UPDATE file_metadata
                 SET extraction_status = ?1,
                     extracted_char_len = ?2,
                     extraction_error = ?3
                 WHERE id = ?4",
            )?;

            for (scan_item, extracted, keywords_json) in items {
                let key = Self::cache_key(scan_item);
                let status_str = extracted.content.status.as_db_str();
                cache_stmt.execute(rusqlite::params![
                    key,
                    EXTRACTOR_VERSION,
                    status_str,
                    keywords_json,
                    extracted.content.summary_hash,
                    now,
                ])?;
                meta_stmt.execute(rusqlite::params![
                    status_str,
                    i64::try_from(extracted.content.char_len).unwrap_or(i64::MAX),
                    extracted.content.error,
                    extracted.file_meta_id,
                ])?;
            }
        }

        tx.commit()?;
        Ok(())
    }
}
