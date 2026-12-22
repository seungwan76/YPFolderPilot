//! Project marker, managed folder, system file, and exclusion detection helpers.

use std::path::Path;

/// Canonical folder name for unclassified, singleton, and low-confidence items.
pub const RESOURCES_FOLDER_NAME: &str = "00. Resources";

const EXACT_PROJECT_MARKERS: &[&str] = &[
    ".git",
    "cargo.toml",
    "package.json",
    "pom.xml",
    "build.gradle",
    "build.gradle.kts",
    "pyproject.toml",
    "cmakelists.txt",
    "makefile",
    "go.mod",
    ".obsidian",
];

const SUFFIX_PROJECT_MARKERS: &[&str] = &[".sln", ".xcodeproj", ".app"];

const PROTECTED_SYSTEM_NAMES: &[&str] = &[
    "desktop.ini",
    "thumbs.db",
    "ntuser.dat",
    "$recycle.bin",
    "system volume information",
];

const GENERIC_DUMP_DIRS: &[&str] = &[
    "downloads",
    "download",
    "desktop",
    "documents",
    "document",
    "docs",
    "temp",
    "tmp",
    "misc",
    "other",
    "others",
    "inbox",
    "unsorted",
    "new folder",
    "00. resources",
    "새 폴더",
    "새폴더",
    "다운로드",
    "바탕화면",
    "문서",
    "기타",
    "자료",
    "자료모음",
    "정리",
    "정리필요",
    "미분류",
    "임시",
    "임시폴더",
    "백업",
    "backup",
];

/// Returns `true` if `name` matches `00. Resources` (case-insensitive for Windows).
#[must_use]
pub fn is_resources_folder(name: &str) -> bool {
    name.trim().eq_ignore_ascii_case(RESOURCES_FOLDER_NAME)
}

/// Returns `true` if `name` matches a numbered topic folder (`01. Topic`, `02. ...`),
/// excluding `00. Resources`.
#[must_use]
pub fn is_managed_topic_folder(name: &str) -> bool {
    if is_resources_folder(name) {
        return false;
    }
    is_managed_folder(name)
}

/// Returns `true` if `name` matches `^\d{2,}\.\s+.+$` (including `00. Resources`).
#[must_use]
pub fn is_managed_folder(name: &str) -> bool {
    let bytes = name.as_bytes();
    let mut i = 0;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i < 2 || i + 2 >= bytes.len() {
        return false;
    }
    if bytes[i] != b'.' || !bytes[i + 1].is_ascii_whitespace() {
        return false;
    }
    !name[i + 1..].trim().is_empty()
}

/// Returns `true` if `name` is a generic unorganized dump folder that should be flattened
/// rather than preserved as an atomic folder.
#[must_use]
pub fn is_generic_dump_folder(name: &str) -> bool {
    let lower = name.trim().to_lowercase();
    GENERIC_DUMP_DIRS.contains(&lower.as_str())
}

/// Returns `true` if `name` is a 4-digit calendar year folder name (`1900..=2100`).
#[must_use]
pub fn is_year_folder_name(name: &str) -> bool {
    let trimmed = name.trim();
    trimmed.len() == 4
        && trimmed.chars().all(|c| c.is_ascii_digit())
        && trimmed
            .parse::<u16>()
            .is_ok_and(|y| (1900..=2100).contains(&y))
}

/// Returns `true` if `dir` already follows a year-organized structure similar to the
/// built-in 3-level hierarchy (`<Topic>/<YYYY>/` or `<Topic>/<SubTopic>/<YYYY>/`).
///
/// Generic dump folders (`Downloads`, `새 폴더`, `자료모음`, etc.) always return `false`.
#[must_use]
pub fn has_year_organized_structure(dir: &Path) -> bool {
    let dir_name = dir
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    if is_generic_dump_folder(&dir_name) {
        return false;
    }

    let Ok(entries) = std::fs::read_dir(dir) else {
        return false;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || is_protected_system_name(&name) {
            continue;
        }
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if !ft.is_dir() || ft.is_symlink() {
            continue;
        }
        if is_year_folder_name(&name) {
            return true;
        }
        if !is_generic_dump_folder(&name)
            && let Ok(sub_entries) = std::fs::read_dir(entry.path())
        {
            for sub in sub_entries.flatten() {
                let sub_name = sub.file_name().to_string_lossy().into_owned();
                if is_year_folder_name(&sub_name)
                    && let Ok(sub_ft) = sub.file_type()
                    && sub_ft.is_dir()
                    && !sub_ft.is_symlink()
                {
                    return true;
                }
            }
        }
    }
    false
}

/// Returns `true` if `dir` appears to be an already-organized folder containing
/// at least one non-hidden subdirectory (e.g. `이력서/삼성/`, `이력서/현대/`).
///
/// Generic dump folders (`Downloads`, `새 폴더`, `자료모음`, etc.) always return `false`.
#[must_use]
pub fn has_organized_subfolders(dir: &Path) -> bool {
    let dir_name = dir
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    if is_generic_dump_folder(&dir_name) {
        return false;
    }

    let Ok(entries) = std::fs::read_dir(dir) else {
        return false;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || is_protected_system_name(&name) {
            continue;
        }
        if let Ok(ft) = entry.file_type()
            && ft.is_dir()
            && !ft.is_symlink()
            && !is_generic_dump_folder(&name)
        {
            return true;
        }
    }
    false
}

/// Returns `true` if `dir` directly contains files belonging to **2 or more**
/// distinct format-prefix families (e.g. `IEEE*` alongside KEPIC `ENB/END/ENE`),
/// signaling that it should be sub-grouped in place rather than locked as atomic.
#[must_use]
pub fn has_mixed_prefix_files(dir: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return false;
    };

    let mut standard_families = std::collections::BTreeSet::new();
    let mut generic_counts: std::collections::BTreeMap<String, usize> =
        std::collections::BTreeMap::new();

    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || is_protected_system_name(&name) {
            continue;
        }
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if !ft.is_file() {
            continue;
        }
        if let Some(fam) = crate::classifier::prefix::detect_prefix_family(&name) {
            if fam.is_known_standard {
                standard_families.insert(fam.topic_key);
            } else {
                *generic_counts.entry(fam.topic_key).or_insert(0) += 1;
            }
        }
    }

    let active_generic = generic_counts.values().filter(|&&c| c >= 2).count();
    standard_families.len() + active_generic >= 2
}

/// Returns `true` if `dir` or any non-hidden descendant folder (up to `max_depth`)
/// contains mixed format-prefix files OR files spanning 2+ distinct format buckets
/// (e.g. `PDF/` containing `.pdf` files and nested `00. MarkDown/` containing `.md` files).
#[must_use]
pub fn subtree_has_mixed_prefix_files(dir: &Path, max_depth: usize) -> bool {
    let mut format_buckets = std::collections::BTreeSet::new();
    collect_subtree_formats(dir, max_depth, &mut format_buckets) || format_buckets.len() >= 2
}

fn collect_subtree_formats(
    dir: &Path,
    remaining_depth: usize,
    buckets: &mut std::collections::BTreeSet<&'static str>,
) -> bool {
    if has_mixed_prefix_files(dir) {
        return true;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return false;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || is_protected_system_name(&name) {
            continue;
        }
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_file() {
            let ext = Path::new(&name)
                .extension()
                .map(|e| e.to_string_lossy().to_lowercase());
            if let Some((_, label)) =
                crate::organizer::grouping::format_bucket_for_extension(ext.as_deref())
            {
                buckets.insert(label);
            }
        } else if ft.is_dir()
            && !ft.is_symlink()
            && remaining_depth > 0
            && collect_subtree_formats(&entry.path(), remaining_depth - 1, buckets)
        {
            return true;
        }
    }
    false
}

/// Returns `true` if `name` is a protected Windows OS file or folder that must never be moved.
#[must_use]
pub fn is_protected_system_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    PROTECTED_SYSTEM_NAMES.contains(&lower.as_str())
}

/// Inspects direct children of `dir` for project/bundle markers indicating an atomic folder.
#[must_use]
pub fn detect_project_markers(dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };

    let mut markers = Vec::new();
    for entry in entries.flatten() {
        let file_name = entry.file_name().to_string_lossy().into_owned();
        let lower = file_name.to_ascii_lowercase();
        let is_exact = EXACT_PROJECT_MARKERS.contains(&lower.as_str());
        let is_suffix = SUFFIX_PROJECT_MARKERS.iter().any(|s| lower.ends_with(s));
        if is_exact || is_suffix {
            markers.push(file_name);
        }
    }
    markers.sort();
    markers
}

/// Checks whether a file/folder name or relative path matches any user exclude pattern.
///
/// Supports exact segment matches and simple `*` / `?` wildcard globs (case-insensitive).
#[must_use]
pub fn matches_exclude_pattern(name: &str, rel_path: &str, patterns: &[String]) -> bool {
    let name_lower = name.to_lowercase();
    let rel_lower = rel_path.to_lowercase();

    patterns.iter().any(|raw| {
        let pat = raw.trim().to_lowercase();
        if pat.is_empty() {
            return false;
        }
        if pat.contains('*') || pat.contains('?') {
            wildcard_match(&pat, &name_lower) || wildcard_match(&pat, &rel_lower)
        } else {
            name_lower == pat || rel_lower == pat
        }
    })
}

fn wildcard_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let (mut pi, mut ti) = (0, 0);
    let mut star_idx: Option<usize> = None;
    let mut match_idx = 0;

    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star_idx = Some(pi);
            match_idx = ti;
            pi += 1;
        } else if let Some(si) = star_idx {
            pi = si + 1;
            match_idx += 1;
            ti = match_idx;
        } else {
            return false;
        }
    }

    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn managed_folder_detection_handles_resources_and_topics() {
        assert!(is_resources_folder("00. Resources"));
        assert!(is_resources_folder("00. resources"));
        assert!(!is_managed_topic_folder("00. Resources"));

        assert!(is_managed_topic_folder("01. Embedded Linux"));
        assert!(is_managed_topic_folder("12. Reports"));
        assert!(is_managed_topic_folder("100. Hardware"));
        assert!(!is_managed_topic_folder("1. TooShort"));
        assert!(!is_managed_topic_folder("01.   "));
        assert!(!is_managed_topic_folder("notes"));
    }

    #[test]
    fn exclude_patterns_support_exact_and_wildcards() {
        let patterns = vec![
            "node_modules".to_string(),
            "*.tmp".to_string(),
            "build/*".to_string(),
        ];
        assert!(matches_exclude_pattern(
            "node_modules",
            "proj/node_modules",
            &patterns
        ));
        assert!(matches_exclude_pattern(
            "cache.TMP",
            "dir/cache.TMP",
            &patterns
        ));
        assert!(matches_exclude_pattern("out.o", "build/out.o", &patterns));
        assert!(!matches_exclude_pattern(
            "report.pdf",
            "docs/report.pdf",
            &patterns
        ));
    }

    #[test]
    fn project_marker_detection_finds_rust_and_git_folders()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        std::fs::create_dir(dir.path().join(".git"))?;
        std::fs::write(dir.path().join("Cargo.toml"), "[package]\n")?;
        std::fs::write(dir.path().join("README.md"), "hello")?;

        let markers = detect_project_markers(dir.path());
        assert_eq!(markers, vec![".git", "Cargo.toml"]);
        Ok(())
    }
}
