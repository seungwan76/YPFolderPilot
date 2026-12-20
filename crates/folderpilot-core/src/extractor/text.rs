//! Extractors for `.txt`, `.md`, `.csv`, `.ini`, `.html`, and `.htm`.

use crate::extractor::{ExtractedContent, ExtractionLimits, ExtractionStatus, encoding};
use std::{fs::File, io::Read, path::Path, time::Instant};

/// Reads at most `max_bytes` from `path` (plus a small margin for decoding).
pub(crate) fn read_head_bytes(path: &Path, max_bytes: usize) -> std::io::Result<Vec<u8>> {
    let file = File::open(path)?;
    let cap = max_bytes.saturating_add(4096);
    let mut buf = Vec::with_capacity(cap.min(256 * 1024));
    file.take(cap as u64).read_to_end(&mut buf)?;
    Ok(buf)
}

/// Extracts plain text, Markdown (capturing first `#` heading as title), or INI files.
pub fn extract_plain_text(
    path: &Path,
    limits: &ExtractionLimits,
    deadline: Instant,
) -> ExtractedContent {
    if Instant::now() > deadline {
        return ExtractedContent::with_status(ExtractionStatus::Timeout, "extraction timed out");
    }
    let raw = match read_head_bytes(path, limits.max_text_bytes) {
        Ok(b) => b,
        Err(err) => {
            return ExtractedContent::with_status(ExtractionStatus::Error, err.to_string());
        }
    };
    let Some(decoded) = encoding::decode_bytes(&raw) else {
        return ExtractedContent::with_status(
            ExtractionStatus::Error,
            "file appears to contain binary data",
        );
    };

    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let title = if ext == "md" {
        decoded.text.lines().find_map(|line| {
            let trimmed = line.trim();
            trimmed
                .strip_prefix("# ")
                .map(str::trim)
                .filter(|t| !t.is_empty())
                .map(str::to_string)
        })
    } else {
        None
    };

    ExtractedContent::from_text(decoded.text, title, Some(decoded.encoding), limits)
}

/// Extracts header and up to `limits.max_csv_rows` rows from `.csv` files.
pub fn extract_csv(path: &Path, limits: &ExtractionLimits, deadline: Instant) -> ExtractedContent {
    if Instant::now() > deadline {
        return ExtractedContent::with_status(ExtractionStatus::Timeout, "extraction timed out");
    }
    let raw = match read_head_bytes(path, limits.max_text_bytes) {
        Ok(b) => b,
        Err(err) => {
            return ExtractedContent::with_status(ExtractionStatus::Error, err.to_string());
        }
    };
    let Some(decoded) = encoding::decode_bytes(&raw) else {
        return ExtractedContent::with_status(
            ExtractionStatus::Error,
            "csv appears to contain binary data",
        );
    };

    let mut sampled = Vec::new();
    for line in decoded.text.lines().take(limits.max_csv_rows + 1) {
        if Instant::now() > deadline {
            return ExtractedContent::with_status(
                ExtractionStatus::Timeout,
                "csv extraction timed out",
            );
        }
        sampled.push(line.replace(',', " "));
    }
    let header = sampled.first().cloned();
    ExtractedContent::from_text(sampled.join("\n"), header, Some(decoded.encoding), limits)
}

/// Extracts `<title>` and visible text from `.html` / `.htm`, skipping `<script>` and `<style>`.
pub fn extract_html(path: &Path, limits: &ExtractionLimits, deadline: Instant) -> ExtractedContent {
    if Instant::now() > deadline {
        return ExtractedContent::with_status(ExtractionStatus::Timeout, "extraction timed out");
    }
    let raw = match read_head_bytes(path, limits.max_text_bytes.saturating_mul(2)) {
        Ok(b) => b,
        Err(err) => {
            return ExtractedContent::with_status(ExtractionStatus::Error, err.to_string());
        }
    };
    let Some(decoded) = encoding::decode_bytes(&raw) else {
        return ExtractedContent::with_status(
            ExtractionStatus::Error,
            "html appears to contain binary data",
        );
    };

    let title = extract_tag_inner(&decoded.text, "title");
    let stripped = strip_html_tags(&decoded.text, deadline);
    let Some(text) = stripped else {
        return ExtractedContent::with_status(
            ExtractionStatus::Timeout,
            "html extraction timed out",
        );
    };
    ExtractedContent::from_text(text, title, Some(decoded.encoding), limits)
}

fn extract_tag_inner(html: &str, tag: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let start_pos = lower.find(&open)?;
    let after_open = html[start_pos..].find('>')? + start_pos + 1;
    let end_pos = lower[after_open..].find(&close)? + after_open;
    let inner = html[after_open..end_pos].trim();
    if inner.is_empty() {
        None
    } else {
        Some(inner.to_string())
    }
}

fn strip_html_tags(input: &str, deadline: Instant) -> Option<String> {
    let lower = input.to_ascii_lowercase();
    let mut out = String::with_capacity(input.len().min(65536));
    let mut in_tag = false;
    let mut skip_until_end: Option<&str> = None;
    let mut i = 0usize;
    let mut ticks = 0usize;

    while i < input.len() {
        ticks += 1;
        if ticks.is_multiple_of(8192) && Instant::now() > deadline {
            return None;
        }

        if let Some(end_tag) = skip_until_end {
            if let Some(pos) = lower[i..].find(end_tag) {
                i += pos + end_tag.len();
                skip_until_end = None;
                continue;
            }
            break;
        }

        let ch = match input[i..].chars().next() {
            Some(c) => c,
            None => break,
        };

        if ch == '<' {
            let rest = &lower[i..];
            if rest.starts_with("<script") {
                skip_until_end = Some("</script>");
            } else if rest.starts_with("<style") {
                skip_until_end = Some("</style>");
            } else {
                in_tag = true;
            }
            if !out.ends_with(' ') {
                out.push(' ');
            }
        } else if ch == '>' && in_tag {
            in_tag = false;
        } else if !in_tag {
            out.push(ch);
        }

        i += ch.len_utf8();
    }

    let collapsed = out.split_whitespace().collect::<Vec<&str>>().join(" ");
    Some(collapsed)
}
