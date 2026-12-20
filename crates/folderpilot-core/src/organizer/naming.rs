//! Windows-safe sequential folder naming, sanitization, and collision avoidance.

use std::collections::BTreeSet;

/// Soft threshold (chars) above which Preview warns about Windows path length limits.
pub const LONG_PATH_WARNING_THRESHOLD: usize = 240;

const RESERVED_WINDOWS_NAMES: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Replaces Windows-forbidden characters, trims trailing dots/spaces, and avoids reserved names.
#[must_use]
pub fn sanitize_windows_name(raw: &str) -> String {
    let mut cleaned = String::with_capacity(raw.len());
    for ch in raw.chars() {
        let forbidden = matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
            || (ch as u32) <= 0x1F;
        if forbidden {
            cleaned.push('_');
        } else {
            cleaned.push(ch);
        }
    }

    // Collapse repeated spaces cleanly.
    let collapsed = cleaned.split_whitespace().collect::<Vec<&str>>().join(" ");
    let trimmed = collapsed
        .trim_end_matches(|c: char| c == '.' || c.is_whitespace())
        .trim_start()
        .to_string();

    if trimmed.is_empty() {
        return "Untitled".to_string();
    }

    let check_stem = trimmed
        .split('.')
        .next()
        .unwrap_or(&trimmed)
        .to_ascii_uppercase();
    if RESERVED_WINDOWS_NAMES.contains(&check_stem.as_str()) {
        format!("_{trimmed}")
    } else {
        trimmed
    }
}

/// Formats a numbered topic folder name (e.g. `01. Embedded Linux`, expanding width for `>= 100`).
#[must_use]
pub fn format_topic_folder(number: usize, raw_label: &str, digit_width: usize) -> String {
    let safe_label = sanitize_windows_name(raw_label);
    format!("{number:0digit_width$}. {safe_label}")
}

/// Computes minimum zero-padding width for sequential topic numbering (`2` for `< 100`, `3` for `100..999`, ...).
#[must_use]
pub fn numbering_width(max_number: usize) -> usize {
    let digits = max_number.max(1).to_string().len();
    digits.max(2)
}

/// Allocates a Windows case-insensitive unique folder name, appending `(2)`, `(3)`, ... on collision.
#[must_use]
pub fn allocate_unique_folder_name(desired: &str, used_lower: &mut BTreeSet<String>) -> String {
    let sanitized = sanitize_windows_name(desired);
    let key = sanitized.to_lowercase();
    if used_lower.insert(key) {
        return sanitized;
    }

    for counter in 2..=10_000usize {
        let candidate = format!("{sanitized} ({counter})");
        let cand_key = candidate.to_lowercase();
        if used_lower.insert(cand_key) {
            return candidate;
        }
    }

    format!("{sanitized} (overflow)")
}

/// Canonical fallback target for organized entries lacking a Johnny.Decimal number.
pub const UNNUMBERED_FALLBACK_FOLDER: &str = "30. Resources/99. Etc";

/// Returns `true` if a single folder segment begins with a Johnny.Decimal prefix
/// formatted as `"숫자. 폴더네임"` (e.g. `"00. Inbox"`, `"00.01. Needs_Review"`,
/// `"20. Areas"`, `"30. Resources"`, `"99. Etc"`).
#[must_use]
pub fn has_johnny_decimal_prefix(segment: &str) -> bool {
    let trimmed = segment.trim();
    let bytes = trimmed.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i < 2 {
        return false;
    }
    // Optional sub-decimal part `.DD` (e.g. `00.01`).
    if i + 3 < bytes.len()
        && bytes[i] == b'.'
        && bytes[i + 1].is_ascii_digit()
        && bytes[i + 2].is_ascii_digit()
    {
        i += 3;
    }
    if i + 2 >= bytes.len() {
        return false;
    }
    if bytes[i] != b'.' || !bytes[i + 1].is_ascii_whitespace() {
        return false;
    }
    !trimmed[i + 1..].trim().is_empty()
}

/// Converts legacy underscore Johnny.Decimal folder segments (`"20_Areas"`,
/// `"00.01_Needs_Review"`, `"99_Etc"`) into `"숫자. 폴더네임"` format
/// (`"20. Areas"`, `"00.01. Needs_Review"`, `"99. Etc"`).
///
/// Non-JD segments such as `"2026"`, `"07"`, `"2026-12"`, or already-normalized
/// segments are returned trimmed as-is.
#[must_use]
pub fn normalize_johnny_decimal_segment(segment: &str) -> String {
    let trimmed = segment.trim();
    if has_johnny_decimal_prefix(trimmed) {
        return trimmed.to_string();
    }
    let bytes = trimmed.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i < 2 {
        return trimmed.to_string();
    }
    // Optional sub-decimal `.DD` (e.g. `00.01_Needs_Review`).
    if i + 3 < bytes.len()
        && bytes[i] == b'.'
        && bytes[i + 1].is_ascii_digit()
        && bytes[i + 2].is_ascii_digit()
    {
        i += 3;
    }
    if i + 1 < bytes.len() && bytes[i] == b'_' {
        let number = &trimmed[..i];
        let rest = trimmed[i + 1..].trim();
        if !rest.is_empty() {
            return format!("{number}. {rest}");
        }
    }
    trimmed.to_string()
}

/// Normalizes every segment of a relative folder path into `"숫자. 폴더네임"`
/// Johnny.Decimal format where applicable (sanitizing Windows-forbidden chars).
#[must_use]
pub fn normalize_johnny_decimal_path(raw: &str) -> String {
    raw.replace('\\', "/")
        .split('/')
        .map(str::trim)
        .filter(|seg| !seg.is_empty())
        .map(normalize_johnny_decimal_segment)
        .map(|s| sanitize_windows_name(&s))
        .collect::<Vec<_>>()
        .join("/")
}

/// Normalizes a relative folder path and enforces that its top-level folder
/// has a Johnny.Decimal prefix; if missing, returns `fallback` (`"30. Resources/99. Etc"`).
#[must_use]
pub fn enforce_johnny_decimal_path(raw: &str, fallback: &str) -> String {
    let normalized = normalize_johnny_decimal_path(raw);
    let first = normalized.split('/').next().unwrap_or("");
    if has_johnny_decimal_prefix(first) {
        normalized
    } else {
        let fb = normalize_johnny_decimal_path(fallback);
        if has_johnny_decimal_prefix(fb.split('/').next().unwrap_or("")) {
            fb
        } else {
            UNNUMBERED_FALLBACK_FOLDER.to_string()
        }
    }
}

/// Parses an existing managed topic folder name (`01. Topic Name`) into `(number, label)`.
#[must_use]
pub fn parse_managed_folder_number(name: &str) -> Option<(usize, String)> {
    let bytes = name.as_bytes();
    let mut i = 0;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i < 2 || i + 2 >= bytes.len() {
        return None;
    }
    if bytes[i] != b'.' || !bytes[i + 1].is_ascii_whitespace() {
        return None;
    }
    let number = name[..i].parse::<usize>().ok()?;
    let label = name[i + 1..].trim().to_string();
    if label.is_empty() {
        return None;
    }
    Some((number, label))
}

/// Returns a warning message when the combined Windows path approaches `MAX_PATH`.
#[must_use]
pub fn check_long_path(root_display_path: &str, rel_target: &str) -> Option<String> {
    let combined_len = root_display_path.len() + 1 + rel_target.len();
    if combined_len > LONG_PATH_WARNING_THRESHOLD {
        Some(format!(
            "target path length ({combined_len} chars) exceeds {LONG_PATH_WARNING_THRESHOLD} chars; extended \\\\?\\ prefix will be used"
        ))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_windows_forbidden_chars_trailing_dots_and_reserved_names() {
        assert_eq!(
            sanitize_windows_name(r#"A<b>C:D"E/F\G|H?I*J"#),
            "A_b_C_D_E_F_G_H_I_J"
        );
        assert_eq!(sanitize_windows_name("report...  "), "report");
        assert_eq!(sanitize_windows_name("CON"), "_CON");
        assert_eq!(sanitize_windows_name("lpt1.txt"), "_lpt1.txt");
        assert_eq!(sanitize_windows_name("   "), "Untitled");
    }

    #[test]
    fn resolves_case_insensitive_folder_collisions_and_width() {
        let mut used = BTreeSet::new();
        assert_eq!(
            allocate_unique_folder_name("01. Reports", &mut used),
            "01. Reports"
        );
        assert_eq!(
            allocate_unique_folder_name("01. reports", &mut used),
            "01. reports (2)"
        );
        assert_eq!(numbering_width(12), 2);
        assert_eq!(numbering_width(105), 3);
        assert_eq!(
            format_topic_folder(7, "Reports", numbering_width(105)),
            "007. Reports"
        );
    }

    #[test]
    fn parses_existing_managed_folder_numbers() {
        assert_eq!(
            parse_managed_folder_number("01. Embedded Linux"),
            Some((1, "Embedded Linux".to_string()))
        );
        assert!(has_johnny_decimal_prefix("00. Inbox"));
        assert!(has_johnny_decimal_prefix("00.01. Needs_Review"));
        assert!(has_johnny_decimal_prefix("30. Resources"));
        assert!(!has_johnny_decimal_prefix("Misc"));
        assert!(!has_johnny_decimal_prefix("20_Areas"));
        assert_eq!(normalize_johnny_decimal_segment("20_Areas"), "20. Areas");
        assert_eq!(
            normalize_johnny_decimal_segment("00.01_Needs_Review"),
            "00.01. Needs_Review"
        );
        assert_eq!(normalize_johnny_decimal_segment("2026"), "2026");
        assert_eq!(
            normalize_johnny_decimal_path("20_Areas/24_Media_Personal/2026/07"),
            "20. Areas/24. Media_Personal/2026/07"
        );
        assert_eq!(
            enforce_johnny_decimal_path("RandomFolder", UNNUMBERED_FALLBACK_FOLDER),
            "30. Resources/99. Etc"
        );
        assert_eq!(
            parse_managed_folder_number("12. Reports"),
            Some((12, "Reports".to_string()))
        );
        assert_eq!(parse_managed_folder_number("1. Invalid"), None);
    }
}
