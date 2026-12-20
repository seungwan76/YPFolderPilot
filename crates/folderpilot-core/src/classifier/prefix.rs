//! Leading format-prefix and technical-standard family detector.
//!
//! Ensures files sharing the same format prefix (e.g. `IEEE*`, `KEPIC*`,
//! `ENB/END/ENE ####`, `IEC*`, `ISO*`, or repeated custom uppercase codes like
//! `SOP-101` / `SOP-102`) are grouped together deterministically instead of
//! scattering across unrelated keyword topics.

use std::collections::BTreeMap;
use unicode_normalization::UnicodeNormalization;

/// Detected leading format-prefix family for a filename.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrefixFamily {
    /// Canonical family topic key (e.g. `"std_ieee"`, `"std_kepic"`, `"prefix_sop"`).
    pub topic_key: String,
    /// Clean folder label (e.g. `"IEEE"`, `"KEPIC"`, `"SOP"`).
    pub label: String,
    /// True for well-known technical standard families (safe even for 1+ match in mixed folders).
    pub is_known_standard: bool,
    /// Raw matched prefix token (e.g. `"ENB"`, `"IEEE"`).
    pub matched_token: String,
}

const NOISE_PREFIXES: &[&str] = &[
    "IMG",
    "DSC",
    "PXL",
    "VID",
    "MOV",
    "REC",
    "AUD",
    "DOC",
    "DOCX",
    "PDF",
    "XLS",
    "XLSX",
    "PPT",
    "PPTX",
    "TXT",
    "CSV",
    "XML",
    "JSON",
    "HTML",
    "PNG",
    "JPG",
    "JPEG",
    "GIF",
    "ZIP",
    "NEW",
    "OLD",
    "TMP",
    "TEMP",
    "BAK",
    "BACKUP",
    "REV",
    "VER",
    "FINAL",
    "COPY",
    "DRAFT",
    "FILE",
    "SCAN",
    "PART",
    "CH",
    "CHAP",
    "SEC",
    "NO",
    "NUM",
    "VOL",
    "THE",
    "AND",
    "FOR",
    "WITH",
    "FROM",
    "DATA",
    "TEST",
    "NOTE",
    "NOTES",
    "MEMO",
    "LIST",
    "INFO",
    "MISC",
    "USER",
    "PAGE",
    "BOOK",
    "APP",
    "WIN",
    "LOG",
    "SAMPLE",
    "HELLO",
    "UNKNOWN",
    "UNTITLED",
    "REPORT",
    "RESUME",
    "PLAN",
    "SPEC",
    "GUIDE",
    "MANUAL",
    "MEETING",
    "INVOICE",
    "RECEIPT",
    "CONTRACT",
    "SUMMARY",
    "PROJECT",
    "UPDATE",
    "REVIEW",
    "INDEX",
    "README",
    "LICENSE",
    "KAKAOTALK",
    "SCREENSHOT",
    "CHROME",
    "SETUP",
    "INSTALL",
    "START",
    "END",
    "MAIN",
    "CORE",
    "MOD",
    "SUB",
    "SRC",
    "BIN",
    "OUT",
    "REF",
];

/// Well-known standard prefix mappings: `(prefix, topic_key, display_label)`.
const KNOWN_STANDARDS: &[(&str, &str, &str)] = &[
    ("IEEE", "std_ieee", "IEEE"),
    ("KEPIC", "std_kepic", "KEPIC"),
    ("IEC", "std_iec", "IEC"),
    ("ISO", "std_iso", "ISO"),
    ("ANSI", "std_ansi", "ANSI"),
    ("ASME", "std_asme", "ASME"),
    ("ASTM", "std_astm", "ASTM"),
    ("NFPA", "std_nfpa", "NFPA"),
    ("NEMA", "std_nema", "NEMA"),
    ("NUREG", "std_nureg", "NUREG"),
    ("EPRI", "std_epri", "EPRI"),
    ("KEPCO", "std_kepco", "KEPCO"),
    ("KHNP", "std_khnp", "KHNP"),
    ("RFC", "std_rfc", "RFC"),
    ("MIL", "std_mil", "MIL"),
    ("DIN", "std_din", "DIN"),
    ("JIS", "std_jis", "JIS"),
    ("ITU", "std_itu", "ITU"),
    ("ETSI", "std_etsi", "ETSI"),
    ("CSA", "std_csa", "CSA"),
    ("KGS", "std_kgs", "KGS"),
    ("KEC", "std_kec", "KEC"),
];

/// Detects a known technical standard or generic uppercase document-code prefix
/// from a filename (ignoring extension).
#[must_use]
pub fn detect_prefix_family(filename: &str) -> Option<PrefixFamily> {
    let nfc: String = filename.nfc().collect();
    let stem = match nfc.rsplit_once('.') {
        Some((s, _)) if !s.is_empty() => s.trim(),
        _ => nfc.trim(),
    };
    if stem.is_empty() {
        return None;
    }

    // Strip optional leading bracket tag like `[IEEE]` or `(KEPIC)` into plain text.
    let cleaned = stem.trim_start_matches(['[', '(', '{', ' ']);

    // Extract leading ASCII alpha prefix and what immediately follows it.
    let (alpha, rest) = split_leading_alpha(cleaned)?;
    let upper = alpha.to_ascii_uppercase();

    // 1) Check exact known standards (case-insensitive) when followed by boundary or digit.
    let has_boundary_or_digit = match rest.chars().next() {
        None => false,
        Some(ch) => {
            ch.is_ascii_digit()
                || ch == ' '
                || ch == '_'
                || ch == '-'
                || ch == '.'
                || ch == ']'
                || ch == ')'
                || ch == '}'
        }
    };
    if has_boundary_or_digit {
        for &(std_prefix, topic_key, label) in KNOWN_STANDARDS {
            if upper == std_prefix {
                return Some(PrefixFamily {
                    topic_key: topic_key.to_string(),
                    label: label.to_string(),
                    is_known_standard: true,
                    matched_token: upper,
                });
            }
        }
    }

    // Handle merged tokens like `IEEEStd802.11` / `IEEESTD_485`.
    if upper.starts_with("IEEE")
        && (upper.len() == 4 || upper[4..].starts_with("STD") || upper[4..].starts_with('C'))
    {
        return Some(PrefixFamily {
            topic_key: "std_ieee".to_string(),
            label: "IEEE".to_string(),
            is_known_standard: true,
            matched_token: "IEEE".to_string(),
        });
    }

    // 2) KEPIC 3-letter series codes (`EN[A-Z]` followed by digits or separator+digits),
    //    e.g. `ENB 1100`, `END-2110`, `ENE_3000`, `ENA1000`, `ENM 2000`.
    //    Require a following digit so English words like `END_report.pdf` never falsely match.
    if upper.len() == 3
        && upper.starts_with("EN")
        && upper.as_bytes()[2].is_ascii_uppercase()
        && is_kepic_series_letter(upper.as_bytes()[2])
        && starts_with_optional_sep_then_digit(rest)
    {
        return Some(PrefixFamily {
            topic_key: "std_kepic".to_string(),
            label: "KEPIC".to_string(),
            is_known_standard: true,
            matched_token: upper,
        });
    }

    // 3) Korean Industrial Standard (`KS C 9610`, `KS-X-1001`, `KS_A_001`).
    if upper == "KS" && starts_with_ks_code(rest) {
        return Some(PrefixFamily {
            topic_key: "std_ks".to_string(),
            label: "KS".to_string(),
            is_known_standard: true,
            matched_token: "KS".to_string(),
        });
    }

    // 4) Generalized uppercase document-code prefix (e.g. `SOP-101`, `ITCS_02`, `TR-45`).
    //    Must be 2..=10 uppercase letters in the original filename followed by separator+alnum or digits.
    if (2..=10).contains(&alpha.len())
        && alpha.chars().all(|c| c.is_ascii_uppercase())
        && !NOISE_PREFIXES.contains(&upper.as_str())
        && starts_with_code_continuation(rest)
    {
        return Some(PrefixFamily {
            topic_key: format!("prefix_{}", upper.to_ascii_lowercase()),
            label: upper.clone(),
            is_known_standard: false,
            matched_token: upper,
        });
    }

    None
}

/// Counts occurrences of generic (non-standard) prefix families across a list of filenames.
/// Only generic prefixes with count >= 2 are considered strong enough to form a topic group.
#[must_use]
pub fn count_prefix_families<'a, I>(filenames: I) -> BTreeMap<String, usize>
where
    I: IntoIterator<Item = &'a str>,
{
    let mut counts = BTreeMap::new();
    for name in filenames {
        if let Some(fam) = detect_prefix_family(name) {
            *counts.entry(fam.topic_key).or_insert(0) += 1;
        }
    }
    counts
}

fn split_leading_alpha(s: &str) -> Option<(&str, &str)> {
    let mut end = 0;
    for (idx, ch) in s.char_indices() {
        if ch.is_ascii_alphabetic() {
            end = idx + ch.len_utf8();
        } else {
            break;
        }
    }
    if end < 2 {
        return None;
    }
    Some((&s[..end], &s[end..]))
}

fn is_kepic_series_letter(b: u8) -> bool {
    matches!(
        b,
        b'A' | b'B' | b'C' | b'D' | b'E' | b'F' | b'G' | b'H' | b'I' | b'M' | b'N' | b'S' | b'V'
    )
}

fn starts_with_optional_sep_then_digit(rest: &str) -> bool {
    let trimmed = rest.trim_start_matches([' ', '_', '-', '.', ']', ')', '}']);
    trimmed.chars().next().is_some_and(|c| c.is_ascii_digit())
}

fn starts_with_ks_code(rest: &str) -> bool {
    let trimmed = rest.trim_start_matches([' ', '_', '-']);
    let mut chars = trimmed.chars();
    let Some(series) = chars.next() else {
        return false;
    };
    if !series.is_ascii_uppercase() {
        return false;
    }
    let after = chars.as_str().trim_start_matches([' ', '_', '-']);
    after.chars().next().is_some_and(|c| c.is_ascii_digit())
}

fn starts_with_code_continuation(rest: &str) -> bool {
    if rest.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        return true;
    }
    if let Some(first) = rest.chars().next()
        && (first == '-' || first == '_' || first == ' ')
    {
        let after = rest.trim_start_matches(['-', '_', ' ']);
        return after.chars().next().is_some_and(|c| c.is_ascii_digit());
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_ieee_kepic_and_other_standard_prefixes() {
        assert_eq!(
            detect_prefix_family("IEEE Std 802.11.md").map(|f| f.topic_key),
            Some("std_ieee".to_string())
        );
        assert_eq!(
            detect_prefix_family("IEEE_1588-2019.pdf").map(|f| f.topic_key),
            Some("std_ieee".to_string())
        );
        assert_eq!(
            detect_prefix_family("IEEEStdC37.118.md").map(|f| f.topic_key),
            Some("std_ieee".to_string())
        );
        assert_eq!(
            detect_prefix_family("ENB 1100.md").map(|f| f.topic_key),
            Some("std_kepic".to_string())
        );
        assert_eq!(
            detect_prefix_family("END-2110.pdf").map(|f| f.topic_key),
            Some("std_kepic".to_string())
        );
        assert_eq!(
            detect_prefix_family("ENE_3000.md").map(|f| f.topic_key),
            Some("std_kepic".to_string())
        );
        assert_eq!(
            detect_prefix_family("KEPIC ENB 1200.md").map(|f| f.topic_key),
            Some("std_kepic".to_string())
        );
        assert_eq!(
            detect_prefix_family("IEC 61850-7-4.pdf").map(|f| f.topic_key),
            Some("std_iec".to_string())
        );
        assert_eq!(
            detect_prefix_family("KS C 9610.pdf").map(|f| f.topic_key),
            Some("std_ks".to_string())
        );

        // Must NOT falsely match regular English words without standard numbering.
        assert!(detect_prefix_family("END_report.pdf").is_none());
        assert!(detect_prefix_family("IMG_20260101.jpg").is_none());
        assert!(detect_prefix_family("notes.md").is_none());
    }

    #[test]
    fn detects_generic_uppercase_code_prefixes() {
        assert_eq!(
            detect_prefix_family("SOP-101_safety.docx").map(|f| f.topic_key),
            Some("prefix_sop".to_string())
        );
        assert_eq!(
            detect_prefix_family("ITCS_002.pdf").map(|f| f.topic_key),
            Some("prefix_itcs".to_string())
        );
    }
}
