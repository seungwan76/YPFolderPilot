//! Shared Office OpenXML ZIP helper with zip-bomb ratio and size guards.

use crate::extractor::ExtractionLimits;
use quick_xml::{Reader, events::Event};
use std::{fs::File, io::Read, path::Path, time::Instant};
use zip::ZipArchive;

/// Opens an Office OpenXML archive (`.docx`, `.xlsx`, `.pptx`) cleanly.
pub(crate) fn open_office_archive(path: &Path) -> Result<ZipArchive<File>, String> {
    let file = File::open(path).map_err(|e| format!("failed to open archive: {e}"))?;
    ZipArchive::new(file).map_err(|e| format!("invalid zip/office archive: {e}"))
}

/// Reads an archive entry into memory while enforcing zip-bomb limits.
pub(crate) fn read_entry_bounded(
    archive: &mut ZipArchive<File>,
    name: &str,
    compressed_file_size: u64,
    limits: &ExtractionLimits,
    total_read_so_far: &mut u64,
) -> Result<Option<String>, String> {
    let max_budget = limits.max_zip_uncompressed_bytes.min(
        compressed_file_size
            .saturating_mul(limits.max_zip_ratio)
            .max(512 * 1024),
    );

    let entry = match archive.by_name(name) {
        Ok(e) => e,
        Err(zip::result::ZipError::FileNotFound) => return Ok(None),
        Err(err) => return Err(format!("failed to read archive entry '{name}': {err}")),
    };

    if entry.size() > max_budget || total_read_so_far.saturating_add(entry.size()) > max_budget {
        return Err(format!(
            "zip bomb guard triggered while reading '{name}' (declared {} bytes > limit {max_budget} bytes)",
            entry.size()
        ));
    }

    let remaining = max_budget.saturating_sub(*total_read_so_far);
    let read_cap = remaining.saturating_add(1);
    let mut buf = Vec::new();
    entry
        .take(read_cap)
        .read_to_end(&mut buf)
        .map_err(|e| format!("failed to decompress '{name}': {e}"))?;

    if buf.len() as u64 > remaining {
        return Err(format!(
            "zip bomb guard triggered while decompressing '{name}' (exceeded {max_budget} bytes)"
        ));
    }

    *total_read_so_far = total_read_so_far.saturating_add(buf.len() as u64);
    Ok(Some(String::from_utf8_lossy(&buf).into_owned()))
}

/// Extracts all text nodes inside XML matching optional local tag names (e.g. `["t"]`).
pub(crate) fn extract_xml_text_nodes(
    xml: &str,
    target_tags: &[&str],
    max_bytes: usize,
    deadline: Instant,
) -> Result<String, String> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(false);
    let mut out = String::new();
    let mut capture_depth: usize = 0;

    loop {
        if Instant::now() > deadline {
            return Err("timeout".to_string());
        }
        if out.len() >= max_bytes {
            break;
        }
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                if target_tags.is_empty() || matches_local_name(e.name().as_ref(), target_tags) {
                    capture_depth += 1;
                }
            }
            Ok(Event::End(e)) => {
                if (target_tags.is_empty() || matches_local_name(e.name().as_ref(), target_tags))
                    && capture_depth > 0
                {
                    capture_depth -= 1;
                    if !out.ends_with(' ') && !out.is_empty() {
                        out.push(' ');
                    }
                }
            }
            Ok(Event::Text(t)) => {
                if capture_depth > 0
                    && let Ok(text) = t.unescape()
                {
                    let trimmed = text.trim();
                    if !trimmed.is_empty() {
                        out.push_str(trimmed);
                        out.push(' ');
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(err) => return Err(format!("xml parse error: {err}")),
            _ => {}
        }
    }

    Ok(out.trim().to_string())
}

fn matches_local_name(full: &[u8], targets: &[&str]) -> bool {
    let local = match full.iter().position(|&b| b == b':') {
        Some(idx) => &full[idx + 1..],
        None => full,
    };
    targets.iter().any(|t| local == t.as_bytes())
}
