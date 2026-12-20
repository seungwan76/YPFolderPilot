//! SQLite repository for `classification_results`.

use crate::{
    error::CoreError,
    models::{ClassificationEvidence, ClassificationResult, ClassifierSource, ConfidenceTier},
    storage::Database,
};
use rusqlite::params_from_iter;

/// SQLite-backed repository for persisting and loading topic classification outcomes.
pub struct ClassificationRepository<'a> {
    db: &'a Database,
}

impl<'a> ClassificationRepository<'a> {
    /// Creates a new repository bound to an open [`Database`].
    #[must_use]
    pub fn new(db: &'a Database) -> Self {
        Self { db }
    }

    /// Replaces classification results for a scan session atomically in one transaction.
    ///
    /// # Errors
    /// Returns [`CoreError::Database`] or [`CoreError::Serialization`].
    pub fn save_results(
        &self,
        session_id: &str,
        results: &[ClassificationResult],
    ) -> Result<(), CoreError> {
        let conn = self.db.connection();
        let tx = conn.unchecked_transaction()?;

        tx.execute(
            "DELETE FROM classification_results WHERE session_id = ?1",
            [session_id],
        )?;

        {
            let mut stmt = tx.prepare_cached(
                "INSERT INTO classification_results (
                    id, session_id, file_meta_id, topic_key, topic_label,
                    confidence_score, confidence_tier, classifier_source,
                    evidence_json, classified_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            )?;

            for res in results {
                let evidence_json = serde_json::to_string(&res.evidence)?;
                stmt.execute(rusqlite::params![
                    res.id,
                    res.session_id,
                    res.file_meta_id,
                    res.topic_key,
                    res.topic_label,
                    res.confidence_score,
                    res.confidence_tier.as_db_str(),
                    res.classifier_source.as_db_str(),
                    evidence_json,
                    res.classified_at,
                ])?;
            }
        }

        tx.commit()?;
        Ok(())
    }

    /// Loads all classification results for a scan session ordered deterministically.
    ///
    /// # Errors
    /// Returns [`CoreError::Database`] or [`CoreError::Serialization`].
    pub fn load_by_session(
        &self,
        session_id: &str,
    ) -> Result<Vec<ClassificationResult>, CoreError> {
        let mut stmt = self.db.connection().prepare(
            "SELECT id, session_id, file_meta_id, topic_key, topic_label,
                    confidence_score, confidence_tier, classifier_source,
                    evidence_json, classified_at
             FROM classification_results
             WHERE session_id = ?1
             ORDER BY COALESCE(topic_key, '~~~') ASC, confidence_score DESC, file_meta_id ASC",
        )?;

        let rows = stmt.query_map(params_from_iter([session_id]), |row| {
            let tier_raw: String = row.get(6)?;
            let src_raw: String = row.get(7)?;
            let ev_raw: String = row.get(8)?;
            let evidence: ClassificationEvidence =
                serde_json::from_str(&ev_raw).unwrap_or_else(|_| ClassificationEvidence {
                    source: ClassifierSource::LocalHybrid,
                    matched_keywords: Vec::new(),
                    similar_items: Vec::new(),
                    extraction_status: "ERROR".to_string(),
                    decision_reason: "failed to parse stored evidence".to_string(),
                    suggested_filename: None,
                });

            Ok(ClassificationResult {
                id: row.get(0)?,
                session_id: row.get(1)?,
                file_meta_id: row.get(2)?,
                topic_key: row.get(3)?,
                topic_label: row.get(4)?,
                confidence_score: row.get(5)?,
                confidence_tier: ConfidenceTier::from_db_str(&tier_raw),
                classifier_source: ClassifierSource::from_db_str(&src_raw),
                evidence,
                classified_at: row.get(9)?,
            })
        })?;

        let mut results = Vec::new();
        for row in rows {
            results.push(row?);
        }
        Ok(results)
    }
}
