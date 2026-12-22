//! Organization planning models, preview groups, overrides, and Type-State approval gate.

use crate::{
    config::{MediumDefaultAction, RerunMode},
    error::CoreError,
    models::ConfidenceTier,
    utc_now_rfc3339,
};
use serde::{Deserialize, Serialize};

/// Sentinel topic key representing explicit placement into `00. Resources`.
pub const RESOURCES_TOPIC_KEY: &str = "__RESOURCES__";

/// Lifecycle status of an organization plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PlanStatus {
    /// Newly generated plan.
    Draft,
    /// Shown to the user in Preview UI.
    Previewed,
    /// Explicitly approved by the user with verified `plan_hash`.
    Approved,
    /// Executed via a transaction.
    Executed,
    /// Replaced by a newer plan revision.
    Superseded,
}

impl PlanStatus {
    /// Returns the uppercase SQLite storage representation.
    #[must_use]
    pub fn as_db_str(self) -> &'static str {
        match self {
            Self::Draft => "DRAFT",
            Self::Previewed => "PREVIEWED",
            Self::Approved => "APPROVED",
            Self::Executed => "EXECUTED",
            Self::Superseded => "SUPERSEDED",
        }
    }

    /// Parses a SQLite storage string back into [`PlanStatus`].
    #[must_use]
    pub fn from_db_str(raw: &str) -> Self {
        match raw {
            "PREVIEWED" => Self::Previewed,
            "APPROVED" => Self::Approved,
            "EXECUTED" => Self::Executed,
            "SUPERSEDED" => Self::Superseded,
            _ => Self::Draft,
        }
    }
}

/// File system operation planned for execution after approval.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PlanOpType {
    /// Create a topic or `00. Resources` folder.
    CreateDir,
    /// Move a single file directly from original path to target path (single-hop).
    MoveFile,
    /// Move an atomic project folder directly from original path to target path.
    MoveDir,
    /// Remove a directory that became completely empty due to planned moves (ADR-03).
    RemoveEmptyDir,
}

impl PlanOpType {
    /// Returns the uppercase SQLite storage representation.
    #[must_use]
    pub fn as_db_str(self) -> &'static str {
        match self {
            Self::CreateDir => "CREATE_DIR",
            Self::MoveFile => "MOVE_FILE",
            Self::MoveDir => "MOVE_DIR",
            Self::RemoveEmptyDir => "REMOVE_EMPTY_DIR",
        }
    }

    /// Parses a SQLite storage string back into [`PlanOpType`].
    #[must_use]
    pub fn from_db_str(raw: &str) -> Self {
        match raw {
            "CREATE_DIR" => Self::CreateDir,
            "MOVE_DIR" => Self::MoveDir,
            "REMOVE_EMPTY_DIR" => Self::RemoveEmptyDir,
            _ => Self::MoveFile,
        }
    }
}

/// Collision handling policy attached to each planned move.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CollisionStrategy {
    /// No intra-plan collision detected.
    None,
    /// Safe rename suffix (`stem (1).ext`) will be applied; never overwrite.
    AutoRename,
}

impl CollisionStrategy {
    /// Returns the uppercase SQLite storage representation.
    #[must_use]
    pub fn as_db_str(self) -> &'static str {
        match self {
            Self::None => "NONE",
            Self::AutoRename => "AUTO_RENAME",
        }
    }

    /// Parses a SQLite storage string back into [`CollisionStrategy`].
    #[must_use]
    pub fn from_db_str(raw: &str) -> Self {
        match raw {
            "AUTO_RENAME" => Self::AutoRename,
            _ => Self::None,
        }
    }
}

/// Single planned operation inside an [`OrganizationPlan`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanItem {
    /// Unique record ID (`pi_<uuidv7>`).
    pub id: String,
    /// Owning plan ID.
    pub plan_id: String,
    /// Optional reference to `file_metadata.id` (`None` for `CreateDir` / `RemoveEmptyDir`).
    pub file_meta_id: Option<String>,
    /// Deterministic execution order index (`1..=N`).
    pub seq_order: u32,
    /// Operation kind.
    pub op_type: PlanOpType,
    /// Normalized forward-slash source path relative to root (empty for `CreateDir`).
    pub source_rel_path: String,
    /// Normalized forward-slash planned target path relative to root (empty for `RemoveEmptyDir`).
    pub target_rel_path: String,
    /// Target top-level folder label (e.g. `"01. Embedded Linux"` or `"00. Resources"`).
    pub topic_folder: Option<String>,
    /// Classification confidence tier when applicable.
    pub confidence_tier: Option<ConfidenceTier>,
    /// True if manually modified by user in Preview.
    pub user_override: bool,
    /// False when unchecked/excluded by the user in Preview.
    pub enabled: bool,
    /// Collision handling strategy.
    pub collision_strategy: CollisionStrategy,
    /// Optional warning code (`MEDIUM_CONFIDENCE`, `SINGLETON_GROUP`, `NAME_COLLISION`, `LONG_PATH`, ...).
    pub warning_code: Option<String>,
    /// Optional human-readable warning explanation.
    pub warning_message: Option<String>,
}

/// Summary metrics for one destination folder in Preview.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TopicGroupSummary {
    /// Normalized topic key (`__RESOURCES__` for `00. Resources`).
    pub topic_key: String,
    /// Final Windows-safe folder name (e.g. `"01. Embedded Linux"`).
    pub folder_name: String,
    /// Number of move units assigned to this folder (atomic folders count as 1).
    pub item_count: u64,
    /// Number of `Medium` confidence items needing user review.
    pub medium_warning_count: u64,
    /// True for `00. Resources`.
    pub is_resources: bool,
    /// True if reusing an existing managed folder under `Incremental` mode.
    pub is_existing_managed: bool,
}

/// User-supplied Preview override applied before re-running grouping & minimum-2 checks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserOverride {
    /// Target item ID (`file_metadata.id`).
    pub file_meta_id: String,
    /// Optional include/exclude toggle (`Some(false)` excludes item from moves).
    pub enabled: Option<bool>,
    /// Optional forced topic key (`Some("__RESOURCES__")` keeps in `00. Resources`).
    pub target_topic_key: Option<String>,
}

/// Options controlling grouping, naming, and empty-directory removal planning.
#[derive(Debug, Clone)]
pub struct PlanningOptions {
    /// Preview default action for `Medium` confidence items (ADR-06).
    pub medium_default_action: MediumDefaultAction,
    /// Re-run policy (`Incremental` preserves existing managed folder numbers) (ADR-02).
    pub rerun_mode: RerunMode,
    /// Propose removing newly emptied directories (ADR-03).
    pub remove_empty_dirs: bool,
    /// Existing top-level managed folder names already present under root.
    pub existing_managed_folders: Vec<String>,
    /// Optional custom label override for `topic_key -> display_name`.
    pub topic_label_hints: std::collections::BTreeMap<String, String>,
    /// When `true` (default), group files into `<NN>. <Format>/<Topic>/`
    /// (e.g. `01. PDF/IEEE/`, `02. Markdown/KEPIC/`) with >= `min_group_size` files per topic subfolder
    /// and ungrouped files sent to `00. Resources/`.
    pub group_by_format: bool,
    /// Minimum items required per auto-classified topic folder (default `2`).
    pub min_group_size: usize,
    /// Optional custom extension-to-format rules loaded from a user `.md` file.
    pub custom_format_rules: Vec<crate::classifier::rules_md::CustomFormatRule>,
    /// Optional fallback folder path replacing `"00. Resources"` (e.g. `"00_Inbox/00.01_Needs_Review"`).
    pub fallback_folder: Option<String>,
    /// Optional fallback folder path for unnumbered items/topics in `direct_taxonomy_mode`
    /// (defaults to `fallback_folder`, then `"30. Resources/99. Etc"`).
    pub unnumbered_fallback_folder: Option<String>,
    /// When `true`, route directly to exact taxonomy/rule target paths without numeric prefixing.
    pub direct_taxonomy_mode: bool,
    /// When `true` (and neither `group_by_format` nor `direct_taxonomy_mode` is active),
    /// organize files into a 3-level `<NN>. <Topic>/<SubTopic>/<YYYY>/` hierarchy.
    pub topic_subtopic_year_mode: bool,
    /// Optional cap on the number of top-level classification topic folders (`None` = unlimited).
    /// Overflow auto-classified items are placed in `00. Resources` (or rule `fallback_folder`).
    pub max_top_level_topics: Option<usize>,
}

impl Default for PlanningOptions {
    fn default() -> Self {
        Self {
            medium_default_action: MediumDefaultAction::TopicWithWarning,
            rerun_mode: RerunMode::Incremental,
            remove_empty_dirs: true,
            existing_managed_folders: Vec::new(),
            topic_label_hints: std::collections::BTreeMap::new(),
            group_by_format: true,
            min_group_size: 2,
            custom_format_rules: Vec::new(),
            fallback_folder: None,
            unnumbered_fallback_folder: None,
            direct_taxonomy_mode: false,
            topic_subtopic_year_mode: false,
            max_top_level_topics: None,
        }
    }
}

/// Read-only organization plan produced for Preview.
///
/// Cannot be passed directly to the file move executor — it must first be
/// transitioned into an [`ApprovedPlan`] via [`ApprovedPlan::approve`].
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrganizationPlan {
    /// Unique plan identifier (`pl_<uuidv7>`).
    pub id: String,
    /// Owning scan session ID.
    pub session_id: String,
    /// Root display path.
    pub root_path: String,
    /// Deterministic BLAKE3 hash over canonical plan items for approval integrity verification.
    pub plan_hash: String,
    /// Plan lifecycle status.
    pub status: PlanStatus,
    /// Number of non-Resources topic folders.
    pub topic_count: u64,
    /// Number of enabled `MoveFile` + `MoveDir` operations.
    pub move_count: u64,
    /// Number of items remaining in `00. Resources`.
    pub resources_count: u64,
    /// Number of proposed `RemoveEmptyDir` operations.
    pub empty_dir_rm_count: u64,
    /// Number of items carrying warnings.
    pub warning_count: u64,
    /// Destination folder summaries.
    pub groups: Vec<TopicGroupSummary>,
    /// Ordered plan items (`CreateDir` -> `MoveFile`/`MoveDir` -> `RemoveEmptyDir`).
    pub items: Vec<PlanItem>,
    /// Creation timestamp (RFC 3339 UTC).
    pub created_at: String,
    /// Approval timestamp when approved.
    pub approved_at: Option<String>,
}

/// Type-State wrapper guaranteeing a plan passed explicit user confirmation and hash check.
#[derive(Debug, Clone)]
pub struct ApprovedPlan {
    plan: OrganizationPlan,
    approved_at: String,
}

impl ApprovedPlan {
    /// Validates explicit user confirmation and exact `plan_hash` match before allowing execution.
    ///
    /// # Errors
    /// Returns [`CoreError::InvalidConfig`] if unconfirmed, or [`CoreError::PlanStale`] on hash mismatch.
    pub fn approve(
        mut plan: OrganizationPlan,
        expected_plan_hash: &str,
        user_confirmed: bool,
    ) -> Result<Self, CoreError> {
        if !user_confirmed {
            return Err(CoreError::InvalidConfig {
                reason: "explicit user confirmation is required before file operations".to_string(),
            });
        }
        if plan.plan_hash != expected_plan_hash {
            return Err(CoreError::PlanStale {
                plan_id: plan.id,
                reason: "plan hash mismatch — preview may be outdated".to_string(),
            });
        }

        let approved_at = utc_now_rfc3339();
        plan.status = PlanStatus::Approved;
        plan.approved_at = Some(approved_at.clone());
        Ok(Self { plan, approved_at })
    }

    /// Returns the underlying approved [`OrganizationPlan`].
    #[must_use]
    pub fn plan(&self) -> &OrganizationPlan {
        &self.plan
    }

    /// Returns the RFC 3339 UTC timestamp when approval occurred.
    #[must_use]
    pub fn approved_at(&self) -> &str {
        &self.approved_at
    }
}
