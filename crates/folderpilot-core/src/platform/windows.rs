//! Windows-specific file system helpers isolated behind clean safe functions.
//!
//! Includes non-Windows fallbacks so `folderpilot-core` remains portable.

use crate::models::FileAttributes;
use std::path::{Path, PathBuf};

/// Windows reparse tag for NTFS Junctions / directory mount points (`IO_REPARSE_TAG_MOUNT_POINT`).
pub const IO_REPARSE_TAG_MOUNT_POINT: u32 = 0xA000_0003;
/// Windows reparse tag for symbolic links (`IO_REPARSE_TAG_SYMLINK`).
pub const IO_REPARSE_TAG_SYMLINK: u32 = 0xA000_000C;

/// Adds the Windows extended-length prefix (`\\?\` or `\\?\UNC\`) for safe long-path access.
#[must_use]
pub fn to_extended_path(path: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        // Windows `\\?\` extended-length paths strictly forbid forward slashes.
        let normalized = path.to_string_lossy().replace('/', r"\");
        if normalized.starts_with(r"\\?\") {
            return PathBuf::from(normalized);
        }
        if !path.is_absolute() {
            return path.to_path_buf();
        }
        if let Some(unc) = normalized.strip_prefix(r"\\") {
            return PathBuf::from(format!(r"\\?\UNC\{unc}"));
        }
        PathBuf::from(format!(r"\\?\{normalized}"))
    }
    #[cfg(not(windows))]
    {
        path.to_path_buf()
    }
}

/// Strips the Windows extended-length prefix (`\\?\` or `\\?\UNC\`) for display purposes.
#[must_use]
pub fn strip_extended_prefix(path: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        let raw = path.to_string_lossy();
        if let Some(unc) = raw.strip_prefix(r"\\?\UNC\") {
            return PathBuf::from(format!(r"\\{unc}"));
        }
        if let Some(normal) = raw.strip_prefix(r"\\?\") {
            return PathBuf::from(normal);
        }
        path.to_path_buf()
    }
    #[cfg(not(windows))]
    {
        path.to_path_buf()
    }
}

/// Extracts OS file attributes (hidden, system, read-only, reparse point & tag).
#[must_use]
pub fn read_attributes(path: &Path, meta: &std::fs::Metadata) -> FileAttributes {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_READONLY: u32 = 0x0000_0001;
        const FILE_ATTRIBUTE_HIDDEN: u32 = 0x0000_0002;
        const FILE_ATTRIBUTE_SYSTEM: u32 = 0x0000_0004;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0000_0400;

        let attrs = meta.file_attributes();
        let reparse_point =
            (attrs & FILE_ATTRIBUTE_REPARSE_POINT) != 0 || meta.file_type().is_symlink();
        let reparse_tag = if reparse_point {
            query_reparse_tag(path)
        } else {
            None
        };

        FileAttributes {
            hidden: (attrs & FILE_ATTRIBUTE_HIDDEN) != 0,
            system: (attrs & FILE_ATTRIBUTE_SYSTEM) != 0,
            read_only: (attrs & FILE_ATTRIBUTE_READONLY) != 0,
            reparse_point,
            reparse_tag,
        }
    }
    #[cfg(not(windows))]
    {
        let hidden = path
            .file_name()
            .is_some_and(|n| n.to_string_lossy().starts_with('.'));
        FileAttributes {
            hidden,
            system: false,
            read_only: meta.permissions().readonly(),
            reparse_point: meta.file_type().is_symlink(),
            reparse_tag: None,
        }
    }
}

/// Reads `(volume_id, file_id)` using Windows `GetFileInformationByHandle`.
#[cfg_attr(windows, allow(unsafe_code))]
#[must_use]
pub fn read_file_identity(path: &Path) -> (Option<String>, Option<String>) {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::{
            Foundation::{CloseHandle, INVALID_HANDLE_VALUE},
            Storage::FileSystem::{
                BY_HANDLE_FILE_INFORMATION, CreateFileW, FILE_FLAG_BACKUP_SEMANTICS,
                FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
                GetFileInformationByHandle, OPEN_EXISTING,
            },
        };

        let wide: Vec<u16> = path
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();

        // SAFETY: `wide` is null-terminated; requesting zero access attributes allows
        // querying file metadata without modifying or exclusively locking the target.
        let handle = unsafe {
            CreateFileW(
                wide.as_ptr(),
                0,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                std::ptr::null(),
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
                std::ptr::null_mut(),
            )
        };

        if handle == INVALID_HANDLE_VALUE {
            return (None, None);
        }

        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        // SAFETY: `handle` is valid and `info` is a properly aligned initialized struct.
        let ok = unsafe { GetFileInformationByHandle(handle, &mut info) };
        // SAFETY: Closing our owned handle once.
        unsafe { CloseHandle(handle) };

        if ok == 0 {
            return (None, None);
        }

        let vol = format!("{:08x}", info.dwVolumeSerialNumber);
        let idx = ((u64::from(info.nFileIndexHigh)) << 32) | u64::from(info.nFileIndexLow);
        (Some(vol), Some(format!("{idx:016x}")))
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        (None, None)
    }
}

/// Queries available free space in bytes for the volume containing `path`.
#[cfg_attr(windows, allow(unsafe_code))]
#[must_use]
pub fn query_free_space(path: &Path) -> Option<u64> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

        let wide: Vec<u16> = path
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let mut free_available: u64 = 0;

        // SAFETY: `wide` is null-terminated and output pointers are valid local stack values.
        let ok = unsafe {
            GetDiskFreeSpaceExW(
                wide.as_ptr(),
                &mut free_available,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        if ok != 0 { Some(free_available) } else { None }
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        None
    }
}

#[cfg(windows)]
#[allow(unsafe_code)]
fn query_reparse_tag(path: &Path) -> Option<u32> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{FindClose, FindFirstFileW, WIN32_FIND_DATAW};

    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut data = WIN32_FIND_DATAW::default();

    // SAFETY: `wide` is null-terminated and `data` is a properly initialized local buffer.
    let handle = unsafe { FindFirstFileW(wide.as_ptr(), &mut data) };
    if handle == windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE {
        return None;
    }
    // SAFETY: `handle` is valid and closed once before returning.
    unsafe { FindClose(handle) };
    Some(data.dwReserved0)
}

/// Atomically renames/moves `from` to `to` WITHOUT `MOVEFILE_REPLACE_EXISTING`.
///
/// On Windows, calls `MoveFileExW(from, to, 0)` so existing targets fail safely
/// instead of being silently overwritten.
///
/// # Errors
/// Returns the raw OS error (e.g. `AlreadyExists`, `ERROR_NOT_SAME_DEVICE = 17`,
/// `ERROR_SHARING_VIOLATION = 32`, `ERROR_LOCK_VIOLATION = 33`).
#[cfg_attr(windows, allow(unsafe_code))]
pub fn move_no_replace(from: &Path, to: &Path) -> Result<(), std::io::Error> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::MoveFileExW;

        let src_w: Vec<u16> = from
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let dst_w: Vec<u16> = to
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();

        // SAFETY: Both paths are valid null-terminated UTF-16 buffers; flags = 0 forbids replacement.
        let ok = unsafe { MoveFileExW(src_w.as_ptr(), dst_w.as_ptr(), 0) };
        if ok != 0 {
            Ok(())
        } else {
            Err(std::io::Error::last_os_error())
        }
    }
    #[cfg(not(windows))]
    {
        if to.exists() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::AlreadyExists,
                "target already exists",
            ));
        }
        std::fs::rename(from, to)
    }
}

/// Returns `true` when an I/O error represents a cross-volume move failure (`EXDEV` / `ERROR_NOT_SAME_DEVICE`).
#[must_use]
pub fn is_cross_device_error(err: &std::io::Error) -> bool {
    matches!(err.raw_os_error(), Some(17 | 18))
}

/// Returns `true` when an I/O error represents a temporary Windows sharing or lock violation.
#[must_use]
pub fn is_file_locked_error(err: &std::io::Error) -> bool {
    matches!(err.raw_os_error(), Some(32 | 33))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_and_extend_prefix_behave_safely() {
        #[cfg(windows)]
        {
            let plain = Path::new(r"C:\Users\Demo\Docs");
            let extended = to_extended_path(plain);
            assert_eq!(extended, Path::new(r"\\?\C:\Users\Demo\Docs"));
            assert_eq!(strip_extended_prefix(&extended), plain);
            assert_eq!(to_extended_path(&extended), extended);
        }
        #[cfg(not(windows))]
        {
            let plain = Path::new("/tmp/demo");
            assert_eq!(strip_extended_prefix(plain), plain);
        }
    }
}
