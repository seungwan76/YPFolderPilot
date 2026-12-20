//! Extractors for source code (`.c`, `.h`, `.cpp`, `.hpp`, `.rs`, `.py`) and structured config (`.json`, `.xml`, `.yaml`, `.yml`).

use crate::extractor::{
    ExtractedContent, ExtractionLimits, ExtractionStatus, encoding, text::read_head_bytes,
};
use quick_xml::{Reader, events::Event};
use std::{path::Path, time::Instant};

/// Extracts comments, import/include/use directives, and symbol identifiers from source files.
pub fn extract_source_code(
    path: &Path,
    ext: &str,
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
            "source file appears to contain binary data",
        );
    };

    let mut collected = Vec::new();
    for line in decoded.text.lines() {
        if Instant::now() > deadline {
            return ExtractedContent::with_status(
                ExtractionStatus::Timeout,
                "source extraction timed out",
            );
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        let keep = match ext {
            "c" | "h" | "cpp" | "hpp" => {
                trimmed.starts_with("#include")
                    || trimmed.starts_with("#define")
                    || trimmed.starts_with("//")
                    || trimmed.starts_with("/*")
                    || trimmed.starts_with('*')
                    || trimmed.starts_with("struct ")
                    || trimmed.starts_with("class ")
                    || trimmed.starts_with("typedef ")
                    || trimmed.contains('(')
            }
            "rs" => {
                trimmed.starts_with("use ")
                    || trimmed.starts_with("mod ")
                    || trimmed.starts_with("//")
                    || trimmed.starts_with("pub ")
                    || trimmed.starts_with("fn ")
                    || trimmed.starts_with("struct ")
                    || trimmed.starts_with("enum ")
                    || trimmed.starts_with("trait ")
            }
            "py" => {
                trimmed.starts_with("import ")
                    || trimmed.starts_with("from ")
                    || trimmed.starts_with('#')
                    || trimmed.starts_with("def ")
                    || trimmed.starts_with("class ")
            }
            _ => true,
        };

        if keep {
            collected.push(trimmed);
        }
    }

    let text = if collected.is_empty() {
        decoded.text
    } else {
        collected.join("\n")
    };
    ExtractedContent::from_text(text, None, Some(decoded.encoding), limits)
}

/// Extracts JSON keys and string values without keeping excessive punctuation noise.
pub fn extract_json(path: &Path, limits: &ExtractionLimits, deadline: Instant) -> ExtractedContent {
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
            "json appears to contain binary data",
        );
    };

    if let Ok(value) = serde_json::from_str::<serde_json::Value>(&decoded.text) {
        let mut tokens = Vec::new();
        collect_json_strings(&value, &mut tokens, limits.max_text_bytes, deadline);
        let title = match value.get("name").or_else(|| value.get("title")) {
            Some(serde_json::Value::String(s)) => Some(s.clone()),
            _ => None,
        };
        return ExtractedContent::from_text(
            tokens.join(" "),
            title,
            Some(decoded.encoding),
            limits,
        );
    }

    // Truncated or slightly malformed JSON still falls back to raw text tokens.
    ExtractedContent::from_text(decoded.text, None, Some(decoded.encoding), limits)
}

fn collect_json_strings(
    val: &serde_json::Value,
    out: &mut Vec<String>,
    budget: usize,
    deadline: Instant,
) {
    if Instant::now() > deadline {
        return;
    }
    let used: usize = out.iter().map(String::len).sum();
    if used >= budget {
        return;
    }
    match val {
        serde_json::Value::String(s) if !s.trim().is_empty() => out.push(s.trim().to_string()),
        serde_json::Value::Array(items) => {
            for item in items.iter().take(200) {
                collect_json_strings(item, out, budget, deadline);
            }
        }
        serde_json::Value::Object(map) => {
            for (k, v) in map.iter().take(200) {
                out.push(k.clone());
                collect_json_strings(v, out, budget, deadline);
            }
        }
        _ => {}
    }
}

/// Extracts tag names and text content from XML documents.
pub fn extract_xml(path: &Path, limits: &ExtractionLimits, deadline: Instant) -> ExtractedContent {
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
            "xml appears to contain binary data",
        );
    };

    let mut reader = Reader::from_str(&decoded.text);
    reader.config_mut().trim_text(true);
    let mut parts = Vec::new();
    let mut buf_len = 0usize;

    loop {
        if Instant::now() > deadline {
            return ExtractedContent::with_status(
                ExtractionStatus::Timeout,
                "xml extraction timed out",
            );
        }
        if buf_len >= limits.max_text_bytes {
            break;
        }
        match reader.read_event() {
            Ok(Event::Text(t)) => {
                if let Ok(s) = t.unescape() {
                    let trimmed = s.trim();
                    if !trimmed.is_empty() {
                        buf_len += trimmed.len() + 1;
                        parts.push(trimmed.to_string());
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(_) => {
                return ExtractedContent::from_text(
                    decoded.text,
                    None,
                    Some(decoded.encoding),
                    limits,
                );
            }
            _ => {}
        }
    }

    ExtractedContent::from_text(parts.join(" "), None, Some(decoded.encoding), limits)
}

/// Extracts keys, comments, and values from `.yaml` / `.yml` files.
pub fn extract_yaml(path: &Path, limits: &ExtractionLimits, deadline: Instant) -> ExtractedContent {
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
            "yaml appears to contain binary data",
        );
    };

    let cleaned = decoded
        .text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && *l != "---" && *l != "...")
        .collect::<Vec<&str>>()
        .join("\n");
    ExtractedContent::from_text(cleaned, None, Some(decoded.encoding), limits)
}
