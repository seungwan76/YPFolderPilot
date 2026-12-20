//! Security boundary enforcement preventing path traversal and root escapes.

use crate::{error::CoreError, platform::windows};
use std::path::{Component, Path, PathBuf};

/// Enforces that all file system paths remain strictly within a selected root directory.
#[derive(Debug, Clone)]
pub struct RootGuard {
    canonical_root: PathBuf,
    display_root: PathBuf,
    normalized_root_components: Vec<String>,
}

impl RootGuard {
    /// Creates a [`RootGuard`] after verifying that `root` exists and is a directory.
    ///
    /// # Errors
    /// Returns [`CoreError::FileSystem`] if `root` does not exist, cannot be canonicalized,
    /// or is not a directory.
    pub fn new(root: &Path) -> Result<Self, CoreError> {
        let extended = windows::to_extended_path(root);
        let canonical =
            std::fs::canonicalize(&extended).map_err(|source| map_io_error(root, source))?;

        let meta = std::fs::metadata(&canonical).map_err(|source| map_io_error(root, source))?;
        if !meta.is_dir() {
            return Err(CoreError::FileSystem {
                path: root.to_path_buf(),
                source: std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "selected root path is not a directory",
                ),
            });
        }

        let display_root = windows::strip_extended_prefix(&canonical);
        let normalized_root_components = normalize_components(&display_root);

        Ok(Self {
            canonical_root: canonical,
            display_root,
            normalized_root_components,
        })
    }

    /// Returns the canonical root path (may include `\\?\` on Windows for long-path safety).
    #[must_use]
    pub fn canonical_root(&self) -> &Path {
        &self.canonical_root
    }

    /// Returns the human-readable root path without Windows `\\?\` extended prefix.
    #[must_use]
    pub fn display_root(&self) -> &Path {
        &self.display_root
    }

    /// Validates an existing path by canonicalizing it (following links for boundary check)
    /// and verifying it lies within (or equals) the root directory.
    ///
    /// # Errors
    /// Returns [`CoreError::PathOutsideRoot`] if the resolved target escapes root.
    pub fn validate_existing(&self, candidate: &Path) -> Result<PathBuf, CoreError> {
        let canonical = std::fs::canonicalize(windows::to_extended_path(candidate))
            .map_err(|source| map_io_error(candidate, source))?;
        let display = windows::strip_extended_prefix(&canonical);
        let components = normalize_components(&display);

        if !has_component_prefix(&components, &self.normalized_root_components) {
            return Err(CoreError::PathOutsideRoot {
                attempted: display,
                root: self.display_root.clone(),
            });
        }

        Ok(canonical)
    }

    /// Validates a non-existing or planned target path lexically without following symlinks,
    /// rejecting any `..` parent traversal and enforcing strict root prefix containment.
    ///
    /// # Errors
    /// Returns [`CoreError::PathOutsideRoot`] if traversal or prefix escape is detected.
    pub fn validate_new_target(&self, candidate: &Path) -> Result<PathBuf, CoreError> {
        if candidate
            .components()
            .any(|c| matches!(c, Component::ParentDir))
        {
            return Err(CoreError::PathOutsideRoot {
                attempted: candidate.to_path_buf(),
                root: self.display_root.clone(),
            });
        }

        let joined = if candidate.is_absolute() {
            windows::strip_extended_prefix(candidate)
        } else {
            self.display_root.join(candidate)
        };

        let components = normalize_components(&joined);
        if !has_component_prefix(&components, &self.normalized_root_components) {
            return Err(CoreError::PathOutsideRoot {
                attempted: joined,
                root: self.display_root.clone(),
            });
        }

        Ok(windows::to_extended_path(&joined))
    }

    /// Computes a forward-slash normalized relative path under root for display and DB storage.
    ///
    /// # Errors
    /// Returns [`CoreError::PathOutsideRoot`] if `path` does not reside under root.
    pub fn relative_key(&self, path: &Path) -> Result<String, CoreError> {
        let display = windows::strip_extended_prefix(path);
        let full_components = normalize_components(&display);
        if !has_component_prefix(&full_components, &self.normalized_root_components) {
            return Err(CoreError::PathOutsideRoot {
                attempted: display,
                root: self.display_root.clone(),
            });
        }

        let raw_parts: Vec<String> = display
            .components()
            .filter_map(|c| match c {
                Component::Normal(os) => Some(os.to_string_lossy().into_owned()),
                Component::Prefix(p) => Some(p.as_os_str().to_string_lossy().into_owned()),
                Component::RootDir | Component::CurDir | Component::ParentDir => None,
            })
            .collect();

        let root_len = self.normalized_root_components.len();
        if raw_parts.len() <= root_len {
            return Ok(String::new());
        }
        Ok(raw_parts[root_len..].join("/"))
    }
}

fn map_io_error(path: &Path, source: std::io::Error) -> CoreError {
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
}

fn normalize_components(path: &Path) -> Vec<String> {
    let display = windows::strip_extended_prefix(path);
    display
        .components()
        .filter_map(|c| match c {
            Component::Prefix(p) => {
                let s = p.as_os_str().to_string_lossy().into_owned();
                if cfg!(windows) {
                    Some(s.to_ascii_lowercase())
                } else {
                    Some(s)
                }
            }
            Component::Normal(os) => {
                let s = os.to_string_lossy().into_owned();
                if cfg!(windows) {
                    Some(s.to_lowercase())
                } else {
                    Some(s)
                }
            }
            Component::RootDir | Component::CurDir | Component::ParentDir => None,
        })
        .collect()
}

fn has_component_prefix(candidate: &[String], root: &[String]) -> bool {
    if candidate.len() < root.len() {
        return false;
    }
    candidate
        .iter()
        .zip(root.iter())
        .all(|(left, right)| left == right)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn root_guard_blocks_traversal_and_prefix_confusion() -> Result<(), Box<dyn std::error::Error>>
    {
        let base = tempfile::tempdir()?;
        let root_dir = base.path().join("workspace");
        let sibling_dir = base.path().join("workspace_evil");
        std::fs::create_dir_all(&root_dir)?;
        std::fs::create_dir_all(&sibling_dir)?;
        let inside_file = root_dir.join("notes.txt");
        let sibling_file = sibling_dir.join("secret.txt");
        std::fs::write(&inside_file, "ok")?;
        std::fs::write(&sibling_file, "nope")?;

        let guard = RootGuard::new(&root_dir)?;

        // Valid inside path
        assert!(guard.validate_existing(&inside_file).is_ok());
        assert_eq!(guard.relative_key(&inside_file)?, "notes.txt");

        // Sibling with identical string prefix must be rejected
        assert_eq!(
            guard
                .validate_existing(&sibling_file)
                .err()
                .map(|e| e.code()),
            Some("PATH_OUTSIDE_ROOT")
        );
        assert_eq!(
            guard
                .validate_new_target(&sibling_dir.join("new.txt"))
                .err()
                .map(|e| e.code()),
            Some("PATH_OUTSIDE_ROOT")
        );

        // Parent traversal must be rejected
        assert_eq!(
            guard
                .validate_new_target(Path::new("sub/../../outside.txt"))
                .err()
                .map(|e| e.code()),
            Some("PATH_OUTSIDE_ROOT")
        );

        // Relative valid target passes
        assert!(
            guard
                .validate_new_target(Path::new("00. Resources/a.txt"))
                .is_ok()
        );
        Ok(())
    }
}
