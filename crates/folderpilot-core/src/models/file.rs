//! File and directory metadata models produced by the scanner.

use serde::{Deserialize, Serialize};

/// Type of file system entry discovered during scanning.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EntryType {
    /// Regular file.
    File,
    /// Regular directory.
    Dir,
    /// Symbolic link (file or directory).
    Symlink,
    /// Windows NTFS Junction or mount point reparse point.
    Junction,
    /// Other special file system entry.
    Other,
}

impl EntryType {
    /// Returns the uppercase SQLite storage representation.
    #[must_use]
    pub fn as_db_str(self) -> &'static str {
        match self {
            Self::File => "FILE",
            Self::Dir => "DIR",
            Self::Symlink => "SYMLINK",
            Self::Junction => "JUNCTION",
            Self::Other => "OTHER",
        }
    }

    /// Parses a SQLite storage representation back into [`EntryType`].
    #[must_use]
    pub fn from_db_str(raw: &str) -> Self {
        match raw {
            "FILE" => Self::File,
            "DIR" => Self::Dir,
            "SYMLINK" => Self::Symlink,
            "JUNCTION" => Self::Junction,
            _ => Self::Other,
        }
    }
}

/// Role assigned to an entry for organization move-unit semantics (ADR-01).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum MoveUnitRole {
    /// Eligible individual file to classify and move.
    MoveTarget,
    /// General folder whose contents are flattened into individual move targets.
    ContainerFlattened,
    /// Project/bundle folder treated as one atomic move unit (children excluded from queue).
    AtomicFolder,
    /// Symlink, junction, or mount point skipped for safety.
    SkippedLink,
    /// System/protected/excluded/existing-managed entry left untouched.
    Protected,
}

impl MoveUnitRole {
    /// Returns the uppercase SQLite storage representation.
    #[must_use]
    pub fn as_db_str(self) -> &'static str {
        match self {
            Self::MoveTarget => "MOVE_TARGET",
            Self::ContainerFlattened => "CONTAINER_FLATTENED",
            Self::AtomicFolder => "ATOMIC_FOLDER",
            Self::SkippedLink => "SKIPPED_LINK",
            Self::Protected => "PROTECTED",
        }
    }

    /// Parses a SQLite storage representation back into [`MoveUnitRole`].
    #[must_use]
    pub fn from_db_str(raw: &str) -> Self {
        match raw {
            "MOVE_TARGET" => Self::MoveTarget,
            "CONTAINER_FLATTENED" => Self::ContainerFlattened,
            "ATOMIC_FOLDER" => Self::AtomicFolder,
            "SKIPPED_LINK" => Self::SkippedLink,
            _ => Self::Protected,
        }
    }
}

/// Outcome recorded while scanning an individual file system entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ScanStatus {
    /// Scanned normally.
    Ok,
    /// Could not access entry due to permissions.
    PermissionDenied,
    /// Entry metadata could not be read cleanly.
    Corrupt,
    /// Reparse point (symlink/junction) was intentionally skipped.
    LinkSkipped,
    /// Entry matched an exclude pattern or hidden-file filter.
    Excluded,
    /// Existing managed folder (e.g. `01. Topic`) preserved under `Incremental` mode.
    ManagedExisting,
}

impl ScanStatus {
    /// Returns the uppercase SQLite storage representation.
    #[must_use]
    pub fn as_db_str(self) -> &'static str {
        match self {
            Self::Ok => "OK",
            Self::PermissionDenied => "PERMISSION_DENIED",
            Self::Corrupt => "CORRUPT",
            Self::LinkSkipped => "LINK_SKIPPED",
            Self::Excluded => "EXCLUDED",
            Self::ManagedExisting => "MANAGED_EXISTING",
        }
    }

    /// Parses a SQLite storage representation back into [`ScanStatus`].
    #[must_use]
    pub fn from_db_str(raw: &str) -> Self {
        match raw {
            "OK" => Self::Ok,
            "PERMISSION_DENIED" => Self::PermissionDenied,
            "CORRUPT" => Self::Corrupt,
            "LINK_SKIPPED" => Self::LinkSkipped,
            "EXCLUDED" => Self::Excluded,
            _ => Self::ManagedExisting,
        }
    }
}

/// OS-level file attributes captured during scanning.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileAttributes {
    /// True if hidden (`FILE_ATTRIBUTE_HIDDEN` or Unix dotfile).
    pub hidden: bool,
    /// True if system (`FILE_ATTRIBUTE_SYSTEM`).
    pub system: bool,
    /// True if read-only (`FILE_ATTRIBUTE_READONLY`).
    pub read_only: bool,
    /// True if entry is a reparse point (symlink/junction/mount point).
    pub reparse_point: bool,
    /// Raw Windows reparse tag when applicable (e.g. `0xA0000003` for mount point/junction).
    pub reparse_tag: Option<u32>,
}

/// Single scanned file or directory record stored in `file_metadata`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScannedItem {
    /// Unique record ID (`fi_<uuidv7>`).
    pub id: String,
    /// Owning scan session ID.
    pub session_id: String,
    /// Parent directory item ID (`None` for top-level entries inside root).
    pub parent_item_id: Option<String>,
    /// Normalized forward-slash path relative to root directory.
    pub relative_path: String,
    /// Display absolute path (extended `\\?\` prefix stripped for readability).
    pub absolute_path: String,
    /// Entry base name.
    pub name: String,
    /// Lowercase extension without leading dot (`None` for directories or extensionless files).
    pub extension: Option<String>,
    /// Entry kind.
    pub entry_type: EntryType,
    /// Move-unit classification role.
    pub move_unit_role: MoveUnitRole,
    /// File size in bytes (`0` for directories).
    pub size_bytes: u64,
    /// Depth relative to root (`1` for direct children of root).
    pub depth: u32,
    /// Created timestamp (RFC 3339 UTC) when provided by OS.
    pub created_at: Option<String>,
    /// Modified timestamp (RFC 3339 UTC) when provided by OS.
    pub modified_at: Option<String>,
    /// OS attributes.
    pub attributes: FileAttributes,
    /// OS volume-relative file identifier (e.g. NTFS file index) when available.
    pub file_id: Option<String>,
    /// Scan outcome status.
    pub scan_status: ScanStatus,
    /// Content extraction status (populated in Phase 3).
    pub extraction_status: String,
    /// Optional marker reason (e.g. `"Cargo.toml"` for `AtomicFolder`).
    pub note: Option<String>,
}
