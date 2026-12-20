//! Abstracted file system operations for testability and fault injection (Phases 2, 7 & 8).

use crate::{
    error::CoreError,
    models::FileAttributes,
    platform::{hash::hash_file_blake3, windows},
};
use std::{
    fs::{File, OpenOptions},
    io::{Read, Write},
    path::Path,
};

/// OS metadata snapshot captured for a single file system entry.
#[derive(Debug, Clone, Default)]
pub struct OsEntryMetadata {
    /// File size in bytes (`0` for directories).
    pub size_bytes: u64,
    /// True if regular directory (and not a reparse point).
    pub is_dir: bool,
    /// True if regular file.
    pub is_file: bool,
    /// Created timestamp formatted as RFC 3339 UTC.
    pub created_at: Option<String>,
    /// Modified timestamp formatted as RFC 3339 UTC.
    pub modified_at: Option<String>,
    /// OS attributes (hidden, system, read-only, reparse point).
    pub attributes: FileAttributes,
    /// Volume identifier string when available.
    pub volume_id: Option<String>,
    /// Volume-relative file index identifier when available.
    pub file_id: Option<String>,
}

/// Trait encapsulating OS file system queries and mutations.
///
/// Phase 7/8 use mock implementations to test `CrossVolume`, `DiskFull`, `FileLocked`,
/// `HashMismatch`, and mid-transaction crash recovery safely.
pub trait FileSystem: Send + Sync {
    /// Queries metadata without following symbolic links or junctions.
    ///
    /// # Errors
    /// Returns [`CoreError::PermissionDenied`] or [`CoreError::FileSystem`].
    fn symlink_metadata(&self, path: &Path) -> Result<OsEntryMetadata, CoreError>;

    /// Returns `true` if `path` exists (case-insensitive check on Windows NTFS).
    fn exists(&self, path: &Path) -> bool;

    /// Returns the OS volume identifier for the volume containing `path`.
    fn volume_id(&self, path: &Path) -> Option<String>;

    /// Returns available free space in bytes for the volume containing `path`.
    fn free_space(&self, path: &Path) -> Option<u64>;

    /// Creates `path` and any missing parent directories.
    ///
    /// # Errors
    /// Returns [`CoreError::PermissionDenied`] or [`CoreError::FileSystem`].
    fn create_dir_all(&self, path: &Path) -> Result<(), CoreError>;

    /// Removes `path` ONLY if it is an empty directory. Returns `Ok(false)` if non-empty or missing.
    ///
    /// # Errors
    /// Returns [`CoreError::PermissionDenied`] or [`CoreError::FileSystem`].
    fn remove_empty_dir_strict(&self, path: &Path) -> Result<bool, CoreError>;

    /// Atomically renames/moves `from` to `to` without ever overwriting an existing target.
    ///
    /// # Errors
    /// Returns [`CoreError::FileLocked`], [`CoreError::PermissionDenied`], or [`CoreError::FileSystem`].
    fn rename_no_replace(&self, from: &Path, to: &Path) -> Result<(), CoreError>;

    /// Copies file contents from `from` to `to` and flushes `to` with `sync_all()`.
    ///
    /// # Errors
    /// Returns [`CoreError::FileSystem`] or [`CoreError::PermissionDenied`].
    fn copy_file_synced(&self, from: &Path, to: &Path) -> Result<(), CoreError>;

    /// Removes a regular file.
    ///
    /// # Errors
    /// Returns [`CoreError::FileLocked`], [`CoreError::PermissionDenied`], or [`CoreError::FileSystem`].
    fn remove_file(&self, path: &Path) -> Result<(), CoreError>;

    /// Toggles the read-only attribute on a file.
    ///
    /// # Errors
    /// Returns [`CoreError::FileSystem`] or [`CoreError::PermissionDenied`].
    fn set_readonly(&self, path: &Path, readonly: bool) -> Result<(), CoreError>;

    /// Computes a full streaming BLAKE3 hex digest for `path`.
    ///
    /// # Errors
    /// Returns [`CoreError::FileSystem`] or [`CoreError::PermissionDenied`].
    fn hash_file(&self, path: &Path) -> Result<String, CoreError>;
}

/// Default production [`FileSystem`] backed by the local operating system.
#[derive(Debug, Default, Clone, Copy)]
pub struct LocalFileSystem;

impl FileSystem for LocalFileSystem {
    fn symlink_metadata(&self, path: &Path) -> Result<OsEntryMetadata, CoreError> {
        let extended = windows::to_extended_path(path);
        let meta = std::fs::symlink_metadata(&extended).map_err(|e| map_os_err(path, e))?;

        let attributes = windows::read_attributes(&extended, &meta);
        let (volume_id, file_id) = if attributes.reparse_point {
            (None, None)
        } else {
            windows::read_file_identity(&extended)
        };

        Ok(OsEntryMetadata {
            size_bytes: if meta.is_file() { meta.len() } else { 0 },
            is_dir: meta.is_dir() && !attributes.reparse_point,
            is_file: meta.is_file() && !attributes.reparse_point,
            created_at: meta.created().ok().and_then(format_system_time),
            modified_at: meta.modified().ok().and_then(format_system_time),
            attributes,
            volume_id,
            file_id,
        })
    }

    fn exists(&self, path: &Path) -> bool {
        let extended = windows::to_extended_path(path);
        std::fs::symlink_metadata(&extended).is_ok()
    }

    fn volume_id(&self, path: &Path) -> Option<String> {
        let extended = windows::to_extended_path(path);
        windows::read_file_identity(&extended).0
    }

    fn free_space(&self, path: &Path) -> Option<u64> {
        let extended = windows::to_extended_path(path);
        windows::query_free_space(&extended)
    }

    fn create_dir_all(&self, path: &Path) -> Result<(), CoreError> {
        let extended = windows::to_extended_path(path);
        std::fs::create_dir_all(&extended).map_err(|e| map_os_err(path, e))
    }

    fn remove_empty_dir_strict(&self, path: &Path) -> Result<bool, CoreError> {
        let extended = windows::to_extended_path(path);
        let mut iter = match std::fs::read_dir(&extended) {
            Ok(it) => it,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
            Err(e) => return Err(map_os_err(path, e)),
        };
        if iter.next().is_some() {
            // Directory still contains at least one entry (including hidden/system files).
            return Ok(false);
        }
        match std::fs::remove_dir(&extended) {
            Ok(()) => Ok(true),
            Err(e) if e.kind() == std::io::ErrorKind::DirectoryNotEmpty => Ok(false),
            Err(e) => Err(map_os_err(path, e)),
        }
    }

    fn rename_no_replace(&self, from: &Path, to: &Path) -> Result<(), CoreError> {
        let src_ext = windows::to_extended_path(from);
        let dst_ext = windows::to_extended_path(to);
        windows::move_no_replace(&src_ext, &dst_ext).map_err(|e| map_os_err(from, e))
    }

    fn copy_file_synced(&self, from: &Path, to: &Path) -> Result<(), CoreError> {
        let src_ext = windows::to_extended_path(from);
        let dst_ext = windows::to_extended_path(to);

        let mut reader = File::open(&src_ext).map_err(|e| map_os_err(from, e))?;
        let mut writer = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&dst_ext)
            .map_err(|e| map_os_err(to, e))?;

        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let n = reader.read(&mut buf).map_err(|e| map_os_err(from, e))?;
            if n == 0 {
                break;
            }
            writer.write_all(&buf[..n]).map_err(|e| map_os_err(to, e))?;
        }

        writer.flush().map_err(|e| map_os_err(to, e))?;
        writer.sync_all().map_err(|e| map_os_err(to, e))?;
        Ok(())
    }

    fn remove_file(&self, path: &Path) -> Result<(), CoreError> {
        let extended = windows::to_extended_path(path);
        std::fs::remove_file(&extended).map_err(|e| map_os_err(path, e))
    }

    fn set_readonly(&self, path: &Path, readonly: bool) -> Result<(), CoreError> {
        let extended = windows::to_extended_path(path);
        let mut perms = std::fs::metadata(&extended)
            .map_err(|e| map_os_err(path, e))?
            .permissions();
        perms.set_readonly(readonly);
        std::fs::set_permissions(&extended, perms).map_err(|e| map_os_err(path, e))
    }

    fn hash_file(&self, path: &Path) -> Result<String, CoreError> {
        let extended = windows::to_extended_path(path);
        hash_file_blake3(&extended)
    }
}

fn map_os_err(path: &Path, source: std::io::Error) -> CoreError {
    if windows::is_file_locked_error(&source) {
        CoreError::FileLocked {
            path: path.to_path_buf(),
        }
    } else if source.kind() == std::io::ErrorKind::PermissionDenied {
        CoreError::PermissionDenied {
            path: path.to_path_buf(),
        }
    } else {
        CoreError::FileSystem {
            path: path.to_path_buf(),
            source,
        }
    }
}

fn format_system_time(st: std::time::SystemTime) -> Option<String> {
    let dt: time::OffsetDateTime = st.into();
    dt.format(&time::format_description::well_known::Rfc3339)
        .ok()
}
