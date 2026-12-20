//! SQLite repository for `organization_plans` and `plan_items`.

use crate::{
    error::CoreError,
    models::{
        CollisionStrategy, ConfidenceTier, OrganizationPlan, PlanItem, PlanOpType, PlanStatus,
        RESOURCES_TOPIC_KEY, TopicGroupSummary,
    },
    scanner::RESOURCES_FOLDER_NAME,
    storage::Database,
};
use rusqlite::OptionalExtension;
use std::collections::BTreeMap;

/// SQLite-backed repository for read-only organization plans and preview items.
pub struct PlanRepository<'a> {
    db: &'a Database,
}

impl<'a> PlanRepository<'a> {
    /// Creates a new repository bound to an open [`Database`].
    #[must_use]
    pub fn new(db: &'a Database) -> Self {
        Self { db }
    }

    /// Saves an [`OrganizationPlan`] and all ordered [`PlanItem`] rows atomically.
    ///
    /// # Errors
    /// Returns [`CoreError::Database`].
    pub fn save_plan(&self, plan: &OrganizationPlan) -> Result<(), CoreError> {
        let conn = self.db.connection();
        let tx = conn.unchecked_transaction()?;

        tx.execute(
            "INSERT INTO organization_plans (
                id, session_id, root_path, plan_hash, status,
                topic_count, move_count, resources_count, empty_dir_rm_count,
                warning_count, created_at, approved_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            rusqlite::params![
                plan.id,
                plan.session_id,
                plan.root_path,
                plan.plan_hash,
                plan.status.as_db_str(),
                i64::try_from(plan.topic_count).unwrap_or(i64::MAX),
                i64::try_from(plan.move_count).unwrap_or(i64::MAX),
                i64::try_from(plan.resources_count).unwrap_or(i64::MAX),
                i64::try_from(plan.empty_dir_rm_count).unwrap_or(i64::MAX),
                i64::try_from(plan.warning_count).unwrap_or(i64::MAX),
                plan.created_at,
                plan.approved_at,
            ],
        )?;

        {
            let mut stmt = tx.prepare_cached(
                "INSERT INTO plan_items (
                    id, plan_id, file_meta_id, seq_order, op_type,
                    source_rel_path, target_rel_path, topic_folder,
                    confidence_tier, user_override, enabled,
                    collision_strategy, warning_code, warning_message
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
            )?;

            for item in &plan.items {
                stmt.execute(rusqlite::params![
                    item.id,
                    item.plan_id,
                    item.file_meta_id,
                    i64::from(item.seq_order),
                    item.op_type.as_db_str(),
                    item.source_rel_path,
                    item.target_rel_path,
                    item.topic_folder,
                    item.confidence_tier.map(ConfidenceTier::as_db_str),
                    i64::from(item.user_override),
                    i64::from(item.enabled),
                    item.collision_strategy.as_db_str(),
                    item.warning_code,
                    item.warning_message,
                ])?;
            }
        }

        tx.commit()?;
        Ok(())
    }

    /// Loads an [`OrganizationPlan`] including all ordered items and reconstructed group summaries.
    ///
    /// # Errors
    /// Returns [`CoreError::Database`].
    pub fn load_plan(&self, plan_id: &str) -> Result<Option<OrganizationPlan>, CoreError> {
        let header = self
            .db
            .connection()
            .query_row(
                "SELECT id, session_id, root_path, plan_hash, status,
                        topic_count, move_count, resources_count, empty_dir_rm_count,
                        warning_count, created_at, approved_at
                 FROM organization_plans WHERE id = ?1",
                [plan_id],
                |row| {
                    let status_raw: String = row.get(4)?;
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                        PlanStatus::from_db_str(&status_raw),
                        u64::try_from(row.get::<_, i64>(5)?).unwrap_or(0),
                        u64::try_from(row.get::<_, i64>(6)?).unwrap_or(0),
                        u64::try_from(row.get::<_, i64>(7)?).unwrap_or(0),
                        u64::try_from(row.get::<_, i64>(8)?).unwrap_or(0),
                        u64::try_from(row.get::<_, i64>(9)?).unwrap_or(0),
                        row.get::<_, String>(10)?,
                        row.get::<_, Option<String>>(11)?,
                    ))
                },
            )
            .optional()?;

        let Some((
            id,
            session_id,
            root_path,
            plan_hash,
            status,
            topic_count,
            move_count,
            resources_count,
            empty_dir_rm_count,
            warning_count,
            created_at,
            approved_at,
        )) = header
        else {
            return Ok(None);
        };

        let mut stmt = self.db.connection().prepare(
            "SELECT id, plan_id, file_meta_id, seq_order, op_type,
                    source_rel_path, target_rel_path, topic_folder,
                    confidence_tier, user_override, enabled,
                    collision_strategy, warning_code, warning_message
             FROM plan_items
             WHERE plan_id = ?1
             ORDER BY seq_order ASC",
        )?;

        let rows = stmt.query_map([plan_id], |row| {
            let op_raw: String = row.get(4)?;
            let tier_raw: Option<String> = row.get(8)?;
            let coll_raw: String = row.get(11)?;
            Ok(PlanItem {
                id: row.get(0)?,
                plan_id: row.get(1)?,
                file_meta_id: row.get(2)?,
                seq_order: u32::try_from(row.get::<_, i64>(3)?).unwrap_or(0),
                op_type: PlanOpType::from_db_str(&op_raw),
                source_rel_path: row.get(5)?,
                target_rel_path: row.get(6)?,
                topic_folder: row.get(7)?,
                confidence_tier: tier_raw.as_deref().map(ConfidenceTier::from_db_str),
                user_override: row.get::<_, i64>(9)? != 0,
                enabled: row.get::<_, i64>(10)? != 0,
                collision_strategy: CollisionStrategy::from_db_str(&coll_raw),
                warning_code: row.get(12)?,
                warning_message: row.get(13)?,
            })
        })?;

        let mut items = Vec::new();
        for row in rows {
            items.push(row?);
        }

        // Reconstruct group summaries cleanly from move items + create_dir flags.
        let created_dirs: std::collections::BTreeSet<&str> = items
            .iter()
            .filter(|i| i.op_type == PlanOpType::CreateDir)
            .map(|i| i.target_rel_path.as_str())
            .collect();

        let mut group_map: BTreeMap<String, TopicGroupSummary> = BTreeMap::new();
        for item in &items {
            if item.enabled
                && matches!(item.op_type, PlanOpType::MoveFile | PlanOpType::MoveDir)
                && let Some(folder) = &item.topic_folder
            {
                let is_resources = folder.eq_ignore_ascii_case(RESOURCES_FOLDER_NAME);
                let entry = group_map
                    .entry(folder.clone())
                    .or_insert_with(|| TopicGroupSummary {
                        topic_key: if is_resources {
                            RESOURCES_TOPIC_KEY.to_string()
                        } else {
                            folder.clone()
                        },
                        folder_name: folder.clone(),
                        item_count: 0,
                        medium_warning_count: 0,
                        is_resources,
                        is_existing_managed: !created_dirs.contains(folder.as_str()),
                    });
                entry.item_count += 1;
                if item.warning_code.as_deref() == Some("MEDIUM_CONFIDENCE") {
                    entry.medium_warning_count += 1;
                }
            }
        }

        Ok(Some(OrganizationPlan {
            id,
            session_id,
            root_path,
            plan_hash,
            status,
            topic_count,
            move_count,
            resources_count,
            empty_dir_rm_count,
            warning_count,
            groups: group_map.into_values().collect(),
            items,
            created_at,
            approved_at,
        }))
    }

    /// Updates a plan's lifecycle status (and optional `approved_at` timestamp).
    ///
    /// # Errors
    /// Returns [`CoreError::Database`].
    pub fn update_status(
        &self,
        plan_id: &str,
        status: PlanStatus,
        approved_at: Option<&str>,
    ) -> Result<(), CoreError> {
        self.db.connection().execute(
            "UPDATE organization_plans
             SET status = ?1,
                 approved_at = COALESCE(?2, approved_at)
             WHERE id = ?3",
            rusqlite::params![status.as_db_str(), approved_at, plan_id],
        )?;
        Ok(())
    }
}
