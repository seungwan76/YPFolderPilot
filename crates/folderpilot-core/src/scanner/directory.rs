//! Recursive `walkdir`-based directory scanner with cycle, link, and boundary guards.

use crate::{
    cancel::CancelToken,
    config::{MoveUnitMode, RerunMode},
    error::CoreError,
    events::{JobPhase, ProgressEvent, ProgressSink},
    models::{
        EntryType, FileAttributes, MoveUnitRole, RootInfo, ScanOptions, ScanSession,
        ScanSessionStatus, ScanStatus, ScanWarning, ScannedItem,
    },
    platform::{FileSystem, RootGuard, windows},
    scanner::unit_detector::{
        detect_project_markers, has_organized_subfolders, has_year_organized_structure,
        is_managed_folder, is_managed_topic_folder, is_protected_system_name, is_resources_folder,
        matches_exclude_pattern, subtree_has_mixed_prefix_files,
    },
    utc_now_rfc3339,
};
use std::{
    collections::{HashMap, HashSet},
    path::Path,
};
use tracing::{debug, info, warn};
use uuid::Uuid;
use walkdir::WalkDir;

/// Complete output produced by [`scan_directory`].
#[derive(Debug, Clone)]
pub struct ScanOutput {
    /// Session summary metadata.
    pub session: ScanSession,
    /// All discovered entries (including skipped links, protected, and managed items).
    pub items: Vec<ScannedItem>,
    /// Non-fatal warnings encountered during traversal.
    pub warnings: Vec<ScanWarning>,
}

/// Validates a candidate root directory and inspects existing managed folders and markers.
///
/// # Errors
/// Returns [`CoreError::FileSystem`] or [`CoreError::PermissionDenied`] if the path is invalid.
pub fn validate_root(path: &Path, fs: &dyn FileSystem) -> Result<RootInfo, CoreError> {
    let guard = RootGuard::new(path)?;
    let display = guard.display_root().to_path_buf();
    let display_name = display.file_name().map_or_else(
        || display.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    );

    let volume_id = fs.volume_id(guard.canonical_root());
    let free_bytes = fs.free_space(guard.canonical_root());
    let root_project_markers = detect_project_markers(guard.canonical_root());
    let root_has_project_marker = !root_project_markers.is_empty();

    let mut existing_managed_folders = Vec::new();
    let mut has_resources_folder = false;

    if let Ok(entries) = std::fs::read_dir(guard.canonical_root()) {
        for entry in entries.flatten() {
            let entry_path = entry.path();
            if let Ok(meta) = fs.symlink_metadata(&entry_path)
                && meta.is_dir
            {
                let name = entry.file_name().to_string_lossy().into_owned();
                if is_resources_folder(&name) {
                    has_resources_folder = true;
                    existing_managed_folders.push(name);
                } else if is_managed_folder(&name) {
                    existing_managed_folders.push(name);
                }
            }
        }
    }
    existing_managed_folders.sort();

    Ok(RootInfo {
        canonical_path: display.display().to_string(),
        display_name,
        volume_id,
        free_bytes,
        existing_managed_folders,
        has_resources_folder,
        root_has_project_marker,
        root_project_markers,
    })
}

/// Recursively scans `root_path` without following symlinks or junctions and without
/// modifying any file on disk.
///
/// # Errors
/// Returns [`CoreError::FileSystem`] / [`CoreError::PermissionDenied`] if the root itself
/// cannot be accessed. Individual child errors are recorded as non-fatal items/warnings.
pub fn scan_directory(
    job_id: &str,
    root_path: &Path,
    options: &ScanOptions,
    fs: &dyn FileSystem,
    cancel: &CancelToken,
    progress: &dyn ProgressSink,
) -> Result<ScanOutput, CoreError> {
    let guard = RootGuard::new(root_path)?;
    let session_id = format!("sc_{}", Uuid::now_v7());
    let started_at = utc_now_rfc3339();
    let volume_id = fs.volume_id(guard.canonical_root());

    info!(
        %session_id,
        root = %guard.display_root().display(),
        move_unit = ?options.move_unit_mode,
        rerun = ?options.rerun_mode,
        reclassify_resources = options.reclassify_resources_on_rerun,
        "starting directory scan"
    );

    let mut items: Vec<ScannedItem> = Vec::new();
    let mut warnings: Vec<ScanWarning> = Vec::new();
    let mut dir_ids: HashMap<String, String> = HashMap::new();
    let mut visited_identities: HashSet<(String, String)> = HashSet::new();
    let mut total_files: u64 = 0;
    let mut total_dirs: u64 = 0;
    let mut total_bytes: u64 = 0;
    let mut error_count: u64 = 0;
    let mut cancelled = false;

    if let Some(root_vol) = volume_id.clone()
        && let Ok(root_meta) = fs.symlink_metadata(guard.canonical_root())
        && let Some(root_fid) = root_meta.file_id
    {
        visited_identities.insert((root_vol, root_fid));
    }

    let mut walker = WalkDir::new(guard.canonical_root())
        .follow_links(false)
        .sort_by_file_name()
        .into_iter();

    while let Some(next_entry) = walker.next() {
        if cancel.is_cancelled() {
            cancelled = true;
            break;
        }

        let entry = match next_entry {
            Ok(e) => e,
            Err(err) => {
                error_count += 1;
                let err_path = err
                    .path()
                    .map(|p| windows::strip_extended_prefix(p).display().to_string())
                    .unwrap_or_default();
                let is_perm = err
                    .io_error()
                    .is_some_and(|ioe| ioe.kind() == std::io::ErrorKind::PermissionDenied);
                let code = if is_perm {
                    "PERMISSION_DENIED"
                } else {
                    "SCAN_ERROR"
                };
                warn!(code, path = %err_path, error = %err, "non-fatal scan error");
                warnings.push(ScanWarning {
                    code: code.to_string(),
                    path: err_path.clone(),
                    message: err.to_string(),
                });

                if let Some(raw_p) = err.path()
                    && let Ok(rel) = guard.relative_key(raw_p)
                    && !rel.is_empty()
                {
                    let name = raw_p
                        .file_name()
                        .map_or_else(|| rel.clone(), |n| n.to_string_lossy().into_owned());
                    items.push(ScannedItem {
                        id: format!("fi_{}", Uuid::now_v7()),
                        session_id: session_id.clone(),
                        parent_item_id: parent_rel_key(&rel).and_then(|k| dir_ids.get(k).cloned()),
                        relative_path: rel,
                        absolute_path: err_path,
                        name,
                        extension: None,
                        entry_type: EntryType::Other,
                        move_unit_role: MoveUnitRole::Protected,
                        size_bytes: 0,
                        depth: u32::try_from(err.depth()).unwrap_or(u32::MAX),
                        created_at: None,
                        modified_at: None,
                        attributes: FileAttributes::default(),
                        file_id: None,
                        scan_status: if is_perm {
                            ScanStatus::PermissionDenied
                        } else {
                            ScanStatus::Corrupt
                        },
                        extraction_status: "SKIPPED".to_string(),
                        note: Some(err.to_string()),
                    });
                }
                continue;
            }
        };

        if entry.depth() == 0 {
            continue;
        }

        let entry_path = entry.path();
        let rel_path = match guard.relative_key(entry_path) {
            Ok(rel) if !rel.is_empty() => rel,
            Ok(_) => continue,
            Err(err) => {
                warnings.push(ScanWarning {
                    code: err.code().to_string(),
                    path: windows::strip_extended_prefix(entry_path)
                        .display()
                        .to_string(),
                    message: err.to_string(),
                });
                if entry.file_type().is_dir() {
                    walker.skip_current_dir();
                }
                continue;
            }
        };

        let display_path = windows::strip_extended_prefix(entry_path)
            .display()
            .to_string();
        let name = entry.file_name().to_string_lossy().into_owned();
        let depth = u32::try_from(entry.depth()).unwrap_or(u32::MAX);
        let parent_item_id = parent_rel_key(&rel_path).and_then(|k| dir_ids.get(k).cloned());

        let meta = match fs.symlink_metadata(entry_path) {
            Ok(m) => m,
            Err(err) => {
                error_count += 1;
                let status = if matches!(err, CoreError::PermissionDenied { .. }) {
                    ScanStatus::PermissionDenied
                } else {
                    ScanStatus::Corrupt
                };
                warnings.push(ScanWarning {
                    code: err.code().to_string(),
                    path: display_path.clone(),
                    message: err.to_string(),
                });
                items.push(ScannedItem {
                    id: format!("fi_{}", Uuid::now_v7()),
                    session_id: session_id.clone(),
                    parent_item_id,
                    relative_path: rel_path,
                    absolute_path: display_path,
                    name,
                    extension: None,
                    entry_type: EntryType::Other,
                    move_unit_role: MoveUnitRole::Protected,
                    size_bytes: 0,
                    depth,
                    created_at: None,
                    modified_at: None,
                    attributes: FileAttributes::default(),
                    file_id: None,
                    scan_status: status,
                    extraction_status: "SKIPPED".to_string(),
                    note: Some(err.to_string()),
                });
                if entry.file_type().is_dir() {
                    walker.skip_current_dir();
                }
                continue;
            }
        };

        // 1) Never follow symlinks, junctions, or mount points.
        if meta.attributes.reparse_point {
            let entry_type = match meta.attributes.reparse_tag {
                Some(windows::IO_REPARSE_TAG_MOUNT_POINT) => EntryType::Junction,
                _ => EntryType::Symlink,
            };
            warnings.push(ScanWarning {
                code: "LINK_SKIPPED".to_string(),
                path: display_path.clone(),
                message: "skipped symlink/junction to prevent escaping root boundary".to_string(),
            });
            items.push(ScannedItem {
                id: format!("fi_{}", Uuid::now_v7()),
                session_id: session_id.clone(),
                parent_item_id,
                relative_path: rel_path,
                absolute_path: display_path,
                name,
                extension: None,
                entry_type,
                move_unit_role: MoveUnitRole::SkippedLink,
                size_bytes: 0,
                depth,
                created_at: meta.created_at,
                modified_at: meta.modified_at,
                attributes: meta.attributes,
                file_id: None,
                scan_status: ScanStatus::LinkSkipped,
                extraction_status: "SKIPPED".to_string(),
                note: None,
            });
            if entry.file_type().is_dir() {
                walker.skip_current_dir();
            }
            continue;
        }

        // 2) Cycle protection for directories via (volume_id, file_id).
        if meta.is_dir
            && let (Some(vol), Some(fid)) = (&meta.volume_id, &meta.file_id)
            && !visited_identities.insert((vol.clone(), fid.clone()))
        {
            warnings.push(ScanWarning {
                code: "CYCLE_SKIPPED".to_string(),
                path: display_path.clone(),
                message: "skipped directory cycle".to_string(),
            });
            walker.skip_current_dir();
            continue;
        }

        let item_id = format!("fi_{}", Uuid::now_v7());
        let is_system = meta.attributes.system || is_protected_system_name(&name);
        let is_hidden_excluded = meta.attributes.hidden && !options.include_hidden;
        let is_pattern_excluded =
            matches_exclude_pattern(&name, &rel_path, &options.exclude_patterns);

        let (entry_type, move_unit_role, scan_status, note, should_skip_dir) = if meta.is_dir {
            total_dirs += 1;
            dir_ids.insert(rel_path.clone(), item_id.clone());

            if is_system {
                (
                    EntryType::Dir,
                    MoveUnitRole::Protected,
                    ScanStatus::Excluded,
                    Some("protected system directory".to_string()),
                    true,
                )
            } else if is_hidden_excluded || is_pattern_excluded {
                (
                    EntryType::Dir,
                    MoveUnitRole::Protected,
                    ScanStatus::Excluded,
                    Some(if is_pattern_excluded {
                        "excluded by pattern".to_string()
                    } else {
                        "hidden directory excluded".to_string()
                    }),
                    true,
                )
            } else if depth == 1 && options.rerun_mode == RerunMode::Incremental {
                if is_resources_folder(&name) {
                    if options.reclassify_resources_on_rerun {
                        (
                            EntryType::Dir,
                            MoveUnitRole::ContainerFlattened,
                            ScanStatus::Ok,
                            Some(
                                "00. Resources included for re-classification (ADR-02)".to_string(),
                            ),
                            false,
                        )
                    } else {
                        (
                            EntryType::Dir,
                            MoveUnitRole::Protected,
                            ScanStatus::ManagedExisting,
                            Some("00. Resources preserved".to_string()),
                            true,
                        )
                    }
                } else if is_managed_topic_folder(&name) {
                    if subtree_has_mixed_prefix_files(entry_path, 6) {
                        (
                            EntryType::Dir,
                            MoveUnitRole::ContainerFlattened,
                            ScanStatus::Ok,
                            Some("mixed format prefixes — sub-group in place".to_string()),
                            false,
                        )
                    } else {
                        (
                            EntryType::Dir,
                            MoveUnitRole::Protected,
                            ScanStatus::ManagedExisting,
                            Some("existing managed topic folder preserved (ADR-02)".to_string()),
                            true,
                        )
                    }
                } else {
                    classify_regular_dir(entry_path, options.move_unit_mode)
                }
            } else {
                classify_regular_dir(entry_path, options.move_unit_mode)
            }
        } else if meta.is_file {
            total_files += 1;
            total_bytes = total_bytes.saturating_add(meta.size_bytes);

            if is_system {
                (
                    EntryType::File,
                    MoveUnitRole::Protected,
                    ScanStatus::Excluded,
                    Some("protected system file".to_string()),
                    false,
                )
            } else if is_hidden_excluded || is_pattern_excluded {
                (
                    EntryType::File,
                    MoveUnitRole::Protected,
                    ScanStatus::Excluded,
                    Some(if is_pattern_excluded {
                        "excluded by pattern".to_string()
                    } else {
                        "hidden file excluded".to_string()
                    }),
                    false,
                )
            } else {
                (
                    EntryType::File,
                    MoveUnitRole::MoveTarget,
                    ScanStatus::Ok,
                    None,
                    false,
                )
            }
        } else {
            (
                EntryType::Other,
                MoveUnitRole::Protected,
                ScanStatus::Excluded,
                Some("special entry".to_string()),
                false,
            )
        };

        if should_skip_dir {
            walker.skip_current_dir();
        }

        let extension = if matches!(entry_type, EntryType::File) {
            Path::new(&name)
                .extension()
                .map(|ext| ext.to_string_lossy().to_lowercase())
        } else {
            None
        };

        items.push(ScannedItem {
            id: item_id,
            session_id: session_id.clone(),
            parent_item_id,
            relative_path: rel_path.clone(),
            absolute_path: display_path,
            name,
            extension,
            entry_type,
            move_unit_role,
            size_bytes: meta.size_bytes,
            depth,
            created_at: meta.created_at,
            modified_at: meta.modified_at,
            attributes: meta.attributes,
            file_id: meta.file_id,
            scan_status,
            extraction_status: if matches!(entry_type, EntryType::File)
                && scan_status == ScanStatus::Ok
            {
                "PENDING".to_string()
            } else {
                "SKIPPED".to_string()
            },
            note,
        });

        let processed = total_files + total_dirs;
        if processed == 1 || processed.is_multiple_of(25) {
            progress.on_progress(ProgressEvent {
                job_id: job_id.to_string(),
                phase: JobPhase::Scanning,
                current: processed,
                total: 0,
                percent: 0.0,
                message: format!("Scanned {total_files} files, {total_dirs} folders"),
                current_item: Some(rel_path),
            });
        }
    }

    let status = if cancelled {
        ScanSessionStatus::Cancelled
    } else {
        ScanSessionStatus::Completed
    };

    let session = ScanSession {
        id: session_id,
        root_path: guard.display_root().display().to_string(),
        volume_id,
        move_unit_mode: options.move_unit_mode,
        rerun_mode: options.rerun_mode,
        status,
        total_files,
        total_dirs,
        total_bytes,
        warning_count: u64::try_from(warnings.len()).unwrap_or(u64::MAX),
        error_count,
        started_at,
        completed_at: Some(utc_now_rfc3339()),
    };

    debug!(
        total_files = session.total_files,
        total_dirs = session.total_dirs,
        warnings = session.warning_count,
        status = ?session.status,
        "directory scan finished"
    );

    progress.on_progress(ProgressEvent {
        job_id: job_id.to_string(),
        phase: JobPhase::Scanning,
        current: total_files + total_dirs,
        total: total_files + total_dirs,
        percent: 100.0,
        message: format!("Scan complete: {total_files} files, {total_dirs} folders"),
        current_item: None,
    });

    Ok(ScanOutput {
        session,
        items,
        warnings,
    })
}

fn classify_regular_dir(
    dir_path: &Path,
    mode: MoveUnitMode,
) -> (EntryType, MoveUnitRole, ScanStatus, Option<String>, bool) {
    match mode {
        MoveUnitMode::PreserveFolders => (
            EntryType::Dir,
            MoveUnitRole::AtomicFolder,
            ScanStatus::Ok,
            Some("preserve_folders mode".to_string()),
            true,
        ),
        MoveUnitMode::FlattenAll => {
            let markers = detect_project_markers(dir_path);
            let note = if markers.is_empty() {
                None
            } else {
                Some(format!("project markers present: {}", markers.join(", ")))
            };
            (
                EntryType::Dir,
                MoveUnitRole::ContainerFlattened,
                ScanStatus::Ok,
                note,
                false,
            )
        }
        MoveUnitMode::SmartUnit => {
            let markers = detect_project_markers(dir_path);
            if !markers.is_empty() {
                (
                    EntryType::Dir,
                    MoveUnitRole::AtomicFolder,
                    ScanStatus::Ok,
                    Some(format!("project markers: {}", markers.join(", "))),
                    true,
                )
            } else if has_year_organized_structure(dir_path) {
                (
                    EntryType::Dir,
                    MoveUnitRole::AtomicFolder,
                    ScanStatus::Ok,
                    Some("year-organized folder structure preserved".to_string()),
                    true,
                )
            } else if subtree_has_mixed_prefix_files(dir_path, 6) {
                (
                    EntryType::Dir,
                    MoveUnitRole::ContainerFlattened,
                    ScanStatus::Ok,
                    Some("mixed format prefixes — sub-group in place".to_string()),
                    false,
                )
            } else if has_organized_subfolders(dir_path) {
                (
                    EntryType::Dir,
                    MoveUnitRole::AtomicFolder,
                    ScanStatus::Ok,
                    Some("organized subfolder structure preserved".to_string()),
                    true,
                )
            } else {
                (
                    EntryType::Dir,
                    MoveUnitRole::ContainerFlattened,
                    ScanStatus::Ok,
                    None,
                    false,
                )
            }
        }
    }
}

fn parent_rel_key(rel_path: &str) -> Option<&str> {
    rel_path.rsplit_once('/').map(|(parent, _)| parent)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{events::NoopProgressSink, platform::LocalFileSystem};

    fn default_opts() -> ScanOptions {
        ScanOptions {
            move_unit_mode: MoveUnitMode::SmartUnit,
            rerun_mode: RerunMode::Incremental,
            reclassify_resources_on_rerun: true,
            include_hidden: false,
            exclude_patterns: vec!["node_modules".to_string(), ".git".to_string()],
        }
    }

    #[test]
    fn smart_unit_keeps_project_folder_atomic_and_flattens_regular_dirs()
    -> Result<(), Box<dyn std::error::Error>> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();

        // Regular folder -> flattened
        std::fs::create_dir_all(root.join("Downloads"))?;
        std::fs::write(root.join("Downloads/report.pdf"), b"pdf")?;

        // Project folder -> atomic, child must NOT be queued separately
        std::fs::create_dir_all(root.join("my_rust_app/src"))?;
        std::fs::write(root.join("my_rust_app/Cargo.toml"), b"[package]\n")?;
        std::fs::write(root.join("my_rust_app/src/main.rs"), b"fn main() {}")?;

        // Managed topic folder -> preserved under Incremental
        std::fs::create_dir_all(root.join("01. Reports"))?;
        std::fs::write(root.join("01. Reports/old.pdf"), b"old")?;

        // 00. Resources -> descended when reclassify_resources_on_rerun = true
        std::fs::create_dir_all(root.join("00. Resources"))?;
        std::fs::write(root.join("00. Resources/maybe.txt"), b"hello")?;

        // Protected system file
        std::fs::write(root.join("desktop.ini"), b"[.ShellClassInfo]")?;

        let out = scan_directory(
            "job_test",
            root,
            &default_opts(),
            &LocalFileSystem,
            &CancelToken::new(),
            &NoopProgressSink,
        )?;

        assert_eq!(out.session.status, ScanSessionStatus::Completed);

        let by_rel = |k: &str| out.items.iter().find(|i| i.relative_path == k);

        assert_eq!(
            by_rel("Downloads").map(|i| i.move_unit_role),
            Some(MoveUnitRole::ContainerFlattened)
        );
        assert_eq!(
            by_rel("Downloads/report.pdf").map(|i| i.move_unit_role),
            Some(MoveUnitRole::MoveTarget)
        );
        assert_eq!(
            by_rel("my_rust_app").map(|i| i.move_unit_role),
            Some(MoveUnitRole::AtomicFolder)
        );
        assert!(by_rel("my_rust_app/src/main.rs").is_none());

        assert_eq!(
            by_rel("01. Reports").map(|i| i.scan_status),
            Some(ScanStatus::ManagedExisting)
        );
        assert!(by_rel("01. Reports/old.pdf").is_none());

        assert_eq!(
            by_rel("00. Resources/maybe.txt").map(|i| i.move_unit_role),
            Some(MoveUnitRole::MoveTarget)
        );
        assert_eq!(
            by_rel("desktop.ini").map(|i| i.move_unit_role),
            Some(MoveUnitRole::Protected)
        );
        Ok(())
    }

    #[test]
    fn incremental_skips_resources_when_option_is_disabled()
    -> Result<(), Box<dyn std::error::Error>> {
        let temp = tempfile::tempdir()?;
        std::fs::create_dir_all(temp.path().join("00. Resources"))?;
        std::fs::write(temp.path().join("00. Resources/keep.txt"), b"keep")?;

        let mut opts = default_opts();
        opts.reclassify_resources_on_rerun = false;

        let out = scan_directory(
            "job_test_2",
            temp.path(),
            &opts,
            &LocalFileSystem,
            &CancelToken::new(),
            &NoopProgressSink,
        )?;

        assert!(
            out.items
                .iter()
                .all(|i| i.relative_path != "00. Resources/keep.txt")
        );
        assert!(
            out.items.iter().any(|i| i.relative_path == "00. Resources"
                && i.scan_status == ScanStatus::ManagedExisting)
        );
        Ok(())
    }

    #[test]
    fn empty_root_and_cancel_token_work() -> Result<(), Box<dyn std::error::Error>> {
        let temp = tempfile::tempdir()?;
        let out = scan_directory(
            "job_empty",
            temp.path(),
            &default_opts(),
            &LocalFileSystem,
            &CancelToken::new(),
            &NoopProgressSink,
        )?;
        assert_eq!(out.session.total_files, 0);
        assert_eq!(out.session.total_dirs, 0);

        let token = CancelToken::new();
        token.cancel();
        std::fs::write(temp.path().join("a.txt"), b"a")?;
        let cancelled_out = scan_directory(
            "job_cancel",
            temp.path(),
            &default_opts(),
            &LocalFileSystem,
            &token,
            &NoopProgressSink,
        )?;
        assert_eq!(cancelled_out.session.status, ScanSessionStatus::Cancelled);
        Ok(())
    }

    #[test]
    fn validate_root_detects_managed_folders_and_project_markers()
    -> Result<(), Box<dyn std::error::Error>> {
        let temp = tempfile::tempdir()?;
        std::fs::create_dir(temp.path().join("00. Resources"))?;
        std::fs::create_dir(temp.path().join("01. Embedded Linux"))?;
        std::fs::write(temp.path().join("Cargo.toml"), b"[workspace]\n")?;

        let info = validate_root(temp.path(), &LocalFileSystem)?;
        assert!(info.has_resources_folder);
        assert_eq!(
            info.existing_managed_folders,
            vec!["00. Resources", "01. Embedded Linux"]
        );
        assert!(info.root_has_project_marker);
        assert_eq!(info.root_project_markers, vec!["Cargo.toml"]);
        Ok(())
    }

    #[cfg(windows)]
    #[test]
    fn windows_junction_pointing_outside_root_is_skipped() -> Result<(), Box<dyn std::error::Error>>
    {
        let base = tempfile::tempdir()?;
        let root = base.path().join("root");
        let outside = base.path().join("outside");
        std::fs::create_dir_all(&root)?;
        std::fs::create_dir_all(&outside)?;
        std::fs::write(outside.join("secret.txt"), b"outside")?;
        std::fs::write(root.join("normal.txt"), b"inside")?;

        let junction = root.join("link_out");
        let status = std::process::Command::new("cmd")
            .args([
                "/C",
                "mklink",
                "/J",
                &junction.display().to_string(),
                &outside.display().to_string(),
            ])
            .status()?;
        assert!(status.success());

        let out = scan_directory(
            "job_junction",
            &root,
            &default_opts(),
            &LocalFileSystem,
            &CancelToken::new(),
            &NoopProgressSink,
        )?;

        assert!(
            out.items
                .iter()
                .all(|i| !i.relative_path.contains("secret.txt"))
        );
        let junc_item = out
            .items
            .iter()
            .find(|i| i.relative_path == "link_out")
            .ok_or("missing junction entry")?;
        assert_eq!(junc_item.entry_type, EntryType::Junction);
        assert_eq!(junc_item.move_unit_role, MoveUnitRole::SkippedLink);
        assert_eq!(junc_item.scan_status, ScanStatus::LinkSkipped);
        Ok(())
    }
}
