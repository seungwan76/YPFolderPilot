//! PowerPoint (`.pptx`) OpenXML content extractor.

use crate::extractor::{
    ExtractedContent, ExtractionLimits, ExtractionStatus,
    office_zip::{extract_xml_text_nodes, open_office_archive, read_entry_bounded},
};
use std::{path::Path, time::Instant};

/// Extracts slide text runs (`ppt/slides/slide*.xml`) from `.pptx` files.
pub fn extract_pptx(
    path: &Path,
    file_size: u64,
    limits: &ExtractionLimits,
    deadline: Instant,
) -> ExtractedContent {
    let mut archive = match open_office_archive(path) {
        Ok(a) => a,
        Err(reason) => return ExtractedContent::with_status(ExtractionStatus::Error, reason),
    };

    let mut slide_names: Vec<String> = archive
        .file_names()
        .filter(|name| name.starts_with("ppt/slides/slide") && name.ends_with(".xml"))
        .map(str::to_string)
        .collect();
    slide_names.sort();

    if slide_names.is_empty() {
        return ExtractedContent::with_status(
            ExtractionStatus::Error,
            "no slides found inside pptx archive",
        );
    }

    let mut total_read = 0u64;
    let mut combined = String::new();

    for slide in slide_names.iter().take(50) {
        if Instant::now() > deadline {
            return ExtractedContent::with_status(
                ExtractionStatus::Timeout,
                "pptx extraction timed out",
            );
        }
        if combined.len() >= limits.max_text_bytes {
            break;
        }
        let xml = match read_entry_bounded(&mut archive, slide, file_size, limits, &mut total_read)
        {
            Ok(Some(content)) => content,
            Ok(None) => continue,
            Err(reason) => return ExtractedContent::with_status(ExtractionStatus::Error, reason),
        };
        let remaining = limits.max_text_bytes.saturating_sub(combined.len());
        match extract_xml_text_nodes(&xml, &["t"], remaining, deadline) {
            Ok(text) => {
                if !text.is_empty() {
                    combined.push_str(&text);
                    combined.push('\n');
                }
            }
            Err(reason) if reason == "timeout" => {
                return ExtractedContent::with_status(
                    ExtractionStatus::Timeout,
                    "pptx extraction timed out",
                );
            }
            Err(reason) => return ExtractedContent::with_status(ExtractionStatus::Error, reason),
        }
    }

    ExtractedContent::from_text(combined, None, Some("UTF-8".to_string()), limits)
}
