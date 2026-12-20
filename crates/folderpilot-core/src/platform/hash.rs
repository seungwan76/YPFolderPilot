//! Streaming BLAKE3 hashing helpers for file integrity verification.

use crate::error::CoreError;
use std::{fs::File, io::Read, path::Path};

const HASH_BUF_SIZE: usize = 64 * 1024;

/// Computes the hex-encoded BLAKE3 digest of `path` using streaming 64 KB reads.
///
/// # Errors
/// Returns [`CoreError::FileSystem`] or [`CoreError::PermissionDenied`] on I/O failure.
pub fn hash_file_blake3(path: &Path) -> Result<String, CoreError> {
    let mut file = File::open(path).map_err(|source| {
        if source.kind() == std::io::ErrorKind::PermissionDenied {
            CoreError::PermissionDenied {
                path: path.to_path_buf(),
            }
        } else {
            CoreError::FileSystem {
                path: path.to_path_buf(),
                source,
            }
        }
    })?;

    let mut hasher = blake3::Hasher::new();
    let mut buf = vec![0u8; HASH_BUF_SIZE];
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|source| CoreError::FileSystem {
                path: path.to_path_buf(),
                source,
            })?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }

    Ok(hasher.finalize().to_hex().to_string())
}
