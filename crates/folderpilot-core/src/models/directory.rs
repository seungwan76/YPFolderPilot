//! Directory validation, scan session, filter, and pagination models.

use crate::{
    config::{MoveUnitMode, RerunMode},
    models::file::{EntryType, MoveUnitRole, ScanStatus},
};
use serde::{Deserialize, Serialize};

/// Validation metadata returned when a user selects a root directory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RootInfo {
    /// Canonical display path (without Windows `\\?\` prefix).
    pub canonical_path: String,
    /// Root folder name.
    pub display_name: String,
    /// OS volume identifier when available.
    pub volume_id: Option<String>,
    /// Available bytes on the volume hosting the root directory.
    pub free_bytes: Option<u64>,
    /// Existing managed folders detected directly under root (e.g. `00. Resources`, `01. Reports`).
    pub existing_managed_folders: Vec<String>,
    /// True if `00. Resources` already exists directly under root.
    pub has_resources_folder: bool,
    /// True if the root directory itself contains a project marker (e.g. `.git`, `Cargo.toml`).
    pub root_has_project_marker: bool,
    /// Detected root project markers if any.
    pub root_project_markers: Vec<String>,
}

/// Effective options for a directory scan invocation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanOptions {
    /// Directory move-unit mode (ADR-01).
    pub move_unit_mode: MoveUnitMode,
    /// Re-run behavior on already organized folders (ADR-02).
    pub rerun_mode: RerunMode,
    /// Include items inside `00. Resources/` as candidates on `Incremental` re-runs (ADR-02).
    pub reclassify_resources_on_rerun: bool,
    /// Include hidden files/folders.
    pub include_hidden: bool,
    /// Segment or glob patterns to exclude.
    pub exclude_patterns: Vec<String>,
}

/// Lifecycle state of a scan session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ScanSessionStatus {
    /// Currently walking the file system.
    Scanning,
    /// Completed successfully (possibly with non-fatal warnings).
    Completed,
    /// Cancelled cooperatively by the user.
    Cancelled,
    /// Aborted due to a fatal error.
    Failed,
}

impl ScanSessionStatus {
    /// Returns the uppercase SQLite storage representation.
    #[must_use]
    pub fn as_db_str(self) -> &'static str {
        match self {
            Self::Scanning => "SCANNING",
            Self::Completed => "COMPLETED",
            Self::Cancelled => "CANCELLED",
            Self::Failed => "FAILED",
        }
    }

    /// Parses a SQLite storage representation back into [`ScanSessionStatus`].
    #[must_use]
    pub fn from_db_str(raw: &str) -> Self {
        match raw {
            "SCANNING" => Self::Scanning,
            "COMPLETED" => Self::Completed,
            "CANCELLED" => Self::Cancelled,
            _ => Self::Failed,
        }
    }
}

/// Non-fatal warning raised during scanning.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanWarning {
    /// Stable warning code.
    pub code: String,
    /// Affected path.
    pub path: String,
    /// Human-readable message.
    pub message: String,
}

/// Summary metadata for a scan session stored in `scan_sessions`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanSession {
    /// Session identifier (`sc_<uuidv7>`).
    pub id: String,
    /// Canonical root display path.
    pub root_path: String,
    /// Volume identifier when available.
    pub volume_id: Option<String>,
    /// Effective move-unit mode used during the scan.
    pub move_unit_mode: MoveUnitMode,
    /// Effective rerun mode used during the scan.
    pub rerun_mode: RerunMode,
    /// Session status.
    pub status: ScanSessionStatus,
    /// Total files discovered.
    pub total_files: u64,
    /// Total directories discovered.
    pub total_dirs: u64,
    /// Sum of discovered file sizes in bytes.
    pub total_bytes: u64,
    /// Non-fatal warnings count.
    pub warning_count: u64,
    /// Errors count.
    pub error_count: u64,
    /// Start timestamp (RFC 3339 UTC).
    pub started_at: String,
    /// Completion timestamp (RFC 3339 UTC).
    pub completed_at: Option<String>,
}

/// Filter parameters for paginated `file_metadata` queries.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanItemFilter {
    /// Case-insensitive substring filter against name or relative path.
    pub search: Option<String>,
    /// Filter by entry kind.
    pub entry_type: Option<EntryType>,
    /// Filter by move-unit role.
    pub move_unit_role: Option<MoveUnitRole>,
    /// Filter by scan status.
    pub scan_status: Option<ScanStatus>,
    /// Filter by exact parent directory ID (`""` or `"__ROOT__"` selects direct children of root).
    pub parent_item_id: Option<String>,
    /// Filter by maximum depth (`None` means all depths).
    pub max_depth: Option<u32>,
}

/// Generic paginated query response returned across repository and IPC boundaries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PagedResult<T> {
    /// Items for the requested page.
    pub items: Vec<T>,
    /// Total matching rows across all pages.
    pub total: u64,
    /// 1-based page number.
    pub page: u32,
    /// Page size.
    pub page_size: u32,
}
