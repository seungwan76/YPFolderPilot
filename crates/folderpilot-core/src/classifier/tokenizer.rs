//! Offline Korean/English mixed tokenizer with camelCase/snake_case splitting,
//! Hangul particle stripping, character 2-gram fallback, and stopword filtering.

use std::collections::BTreeMap;
use unicode_normalization::UnicodeNormalization;

const EN_STOPWORDS: &[&str] = &[
    "the",
    "and",
    "for",
    "with",
    "that",
    "this",
    "from",
    "are",
    "was",
    "were",
    "have",
    "has",
    "had",
    "not",
    "but",
    "you",
    "your",
    "all",
    "can",
    "will",
    "just",
    "into",
    "over",
    "after",
    "before",
    "about",
    "more",
    "some",
    "than",
    "then",
    "them",
    "they",
    "their",
    "there",
    "here",
    "when",
    "where",
    "which",
    "while",
    "what",
    "who",
    "how",
    "why",
    "its",
    "out",
    "use",
    "used",
    "using",
    "also",
    "been",
    "being",
    "each",
    "other",
    "such",
    "only",
    "new",
    "old",
    "final",
    "draft",
    "copy",
    "backup",
    "temp",
    "tmp",
    "rev",
    "ver",
    "version",
    "file",
    "doc",
    "docs",
    "document",
    "documents",
    "unknown",
    "misc",
    "untitled",
    "page",
    "true",
    "false",
    "null",
    "none",
    "int",
    "void",
    "char",
    "float",
    "double",
    "const",
    "static",
    "return",
    "pub",
    "fn",
    "let",
    "mut",
    "impl",
    "struct",
    "enum",
    "trait",
    "mod",
    "def",
    "class",
    "import",
    "include",
    "ifdef",
    "endif",
    "define",
    "public",
    "private",
    "protected",
    "self",
    "super",
    "async",
    "await",
];

const KO_STOPWORDS: &[&str] = &[
    "최종",
    "수정",
    "사본",
    "백업",
    "복사본",
    "문서",
    "파일",
    "자료",
    "폴더",
    "새폴더",
    "다운로드",
    "바탕화면",
    "미분류",
    "기타",
    "임시",
    "초안",
    "버전",
    "관련",
    "대한",
    "위한",
    "따른",
    "있는",
    "없는",
    "하는",
    "되는",
    "입니다",
    "있습니다",
    "합니다",
    "그리고",
    "하지만",
    "또한",
    "통해",
    "서식",
    "양식",
    "첨부",
    "별첨",
    "최종본",
    "수정본",
    "스캔본",
    "다운",
];

const GENERIC_DIRS: &[&str] = &[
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
    "new folder",
    "00. resources",
    "새 폴더",
    "다운로드",
    "바탕화면",
    "문서",
    "기타",
    "자료",
    "자료모음",
];

const KO_PARTICLES: &[&str] = &[
    "에서는",
    "으로는",
    "에게는",
    "에서도",
    "으로의",
    "에서",
    "으로",
    "에게",
    "까지",
    "부터",
    "처럼",
    "하고",
    "하며",
    "이다",
    "입니다",
    "은",
    "는",
    "이",
    "가",
    "을",
    "를",
    "의",
    "에",
    "로",
    "와",
    "과",
    "및",
    "등",
    "들",
    "도",
    "만",
];

const NOISE_STEM_SUFFIXES: &[&str] = &[
    "_backup", "_bak", "_copy", "_final", "_draft", "_old", "_new", "_temp", "_tmp", "_수정",
    "_최종", "_사본", "_백업", "-backup", "-copy", "-final", "-draft",
];

/// Returns `true` if a parent directory name is too generic to carry topic meaning.
#[must_use]
pub fn is_generic_dir_name(name: &str) -> bool {
    let normalized = name.nfc().collect::<String>().trim().to_lowercase();
    GENERIC_DIRS.contains(&normalized.as_str())
}

/// Computes a normalized stem key for strong Same-Stem grouping
/// (e.g. `linux_driver.c` & `linux_driver.h` -> `linux_driver`, `report_backup.pdf` -> `report`).
#[must_use]
pub fn normalized_stem_key(filename: &str) -> String {
    let nfc: String = filename.nfc().collect();
    let stem = match nfc.rsplit_once('.') {
        Some((s, _)) if !s.is_empty() => s,
        _ => nfc.as_str(),
    };
    let mut cleaned = stem.trim().to_lowercase();

    // Strip trailing "(1)", "(2)" duplicate counters.
    if let Some((before, after)) = cleaned.rsplit_once('(')
        && after.ends_with(')')
        && after[..after.len() - 1].chars().all(|c| c.is_ascii_digit())
    {
        cleaned = before.trim().to_string();
    }

    // Strip trailing noise suffixes once or twice (e.g. `report_final_backup`).
    for _ in 0..2 {
        let mut stripped = false;
        for suffix in NOISE_STEM_SUFFIXES {
            if let Some(prefix) = cleaned.strip_suffix(suffix)
                && !prefix.trim().is_empty()
            {
                cleaned = prefix.trim().to_string();
                stripped = true;
                break;
            }
        }
        // Strip trailing version marker like `_v2` or `-v1`.
        if !stripped
            && let Some(idx) = cleaned.rfind(['_', '-'])
            && let Some(tail) = cleaned.get(idx + 1..)
            && let Some(digits) = tail.strip_prefix('v')
            && !digits.is_empty()
            && digits.chars().all(|c| c.is_ascii_digit())
            && idx >= 2
        {
            cleaned.truncate(idx);
            stripped = true;
        }
        if !stripped {
            break;
        }
    }

    cleaned
}

/// Tokenizes mixed Korean/English text into weighted normalized terms.
///
/// Uses deterministic `BTreeMap` accumulation so iteration order never drifts.
#[must_use]
pub fn tokenize_weighted(input: &str) -> BTreeMap<String, f64> {
    let nfc: String = input.nfc().collect();
    let mut counts: BTreeMap<String, f64> = BTreeMap::new();

    for segment in split_identifier_segments(&nfc) {
        if is_hangul_segment(&segment) {
            let stripped = strip_korean_particle(&segment);
            if stripped.chars().count() >= 2 && !KO_STOPWORDS.contains(&stripped) {
                *counts.entry(stripped.to_string()).or_insert(0.0) += 1.0;

                // Add character 2-gram auxiliary tokens for compound Korean nouns (len >= 4)
                // at low weight so whole-word tokens still dominate similarity & labeling.
                let chars: Vec<char> = stripped.chars().collect();
                if chars.len() >= 4 {
                    for win in chars.windows(2) {
                        let bigram: String = win.iter().collect();
                        if !KO_STOPWORDS.contains(&bigram.as_str()) {
                            *counts.entry(bigram).or_insert(0.0) += 0.15;
                        }
                    }
                }
            }
        } else {
            let lower = segment.to_ascii_lowercase();
            if lower.len() < 2 {
                continue;
            }
            if lower.chars().all(|c| c.is_ascii_digit()) {
                continue;
            }
            // Drop short version markers like v1, v2, rev3.
            if let Some(rest) = lower.strip_prefix('v')
                && !rest.is_empty()
                && rest.chars().all(|c| c.is_ascii_digit())
            {
                continue;
            }
            if EN_STOPWORDS.contains(&lower.as_str()) {
                continue;
            }
            *counts.entry(lower).or_insert(0.0) += 1.0;
        }
    }

    counts
}

fn split_identifier_segments(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut prev: Option<char> = None;

    for ch in text.chars() {
        let is_alnum = ch.is_ascii_alphanumeric() || is_hangul(ch);
        if !is_alnum {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
            prev = None;
            continue;
        }

        if let Some(p) = prev {
            let script_change = is_hangul(p) != is_hangul(ch);
            let camel_boundary = p.is_ascii_lowercase() && ch.is_ascii_uppercase();
            let digit_boundary = (p.is_ascii_alphabetic() && ch.is_ascii_digit())
                || (p.is_ascii_digit() && ch.is_ascii_alphabetic());
            if (script_change || camel_boundary || digit_boundary) && !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
        }

        cur.push(ch);
        prev = Some(ch);
    }

    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn is_hangul(ch: char) -> bool {
    ('\u{AC00}'..='\u{D7A3}').contains(&ch)
}

fn is_hangul_segment(seg: &str) -> bool {
    !seg.is_empty() && seg.chars().all(is_hangul)
}

fn strip_korean_particle(word: &str) -> &str {
    for p in KO_PARTICLES {
        if let Some(stem) = word.strip_suffix(p)
            && stem.chars().count() >= 2
        {
            return stem;
        }
    }
    word
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_camel_snake_and_korean_mixed_identifiers() {
        let tokens = tokenize_weighted("HardwareDesignSpec_v2 임베디드리눅스 드라이버를");
        assert!(tokens.contains_key("hardware"));
        assert!(tokens.contains_key("design"));
        assert!(tokens.contains_key("spec"));
        assert!(!tokens.contains_key("v2"));
        assert!(tokens.contains_key("임베디드리눅스"));
        assert!(tokens.contains_key("리눅"));
        assert!(tokens.contains_key("드라이버"));
    }

    #[test]
    fn normalized_stem_groups_pairs_and_backups() {
        assert_eq!(normalized_stem_key("linux_driver.c"), "linux_driver");
        assert_eq!(normalized_stem_key("linux_driver.h"), "linux_driver");
        assert_eq!(normalized_stem_key("report_backup.pdf"), "report");
        assert_eq!(normalized_stem_key("report (2).pdf"), "report");
        assert_eq!(normalized_stem_key("report_v3.pdf"), "report");
        assert_eq!(normalized_stem_key("설계문서_최종.docx"), "설계문서");
    }
}
