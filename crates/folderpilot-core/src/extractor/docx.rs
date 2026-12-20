//! Word (`.docx`) OpenXML content extractor.

use crate::extractor::{
    ExtractedContent, ExtractionLimits, ExtractionStatus,
    office_zip::{extract_xml_text_nodes, open_office_archive, read_entry_bounded},
};
use std::{path::Path, time::Instant};

/// Extracts title/subject from `docProps/core.xml` and body runs from `word/document.xml`.
pub fn extract_docx(
    path: &Path,
    file_size: u64,
    limits: &ExtractionLimits,
    deadline: Instant,
) -> ExtractedContent {
    let mut archive = match open_office_archive(path) {
        Ok(a) => a,
        Err(reason) => return ExtractedContent::with_status(ExtractionStatus::Error, reason),
    };

    let mut total_read = 0u64;

    let title = match read_entry_bounded(
        &mut archive,
        "docProps/core.xml",
        file_size,
        limits,
        &mut total_read,
    ) {
        Ok(Some(xml)) => extract_xml_text_nodes(&xml, &["title", "subject"], 1024, deadline).ok(),
        Ok(None) => None,
        Err(reason) => return ExtractedContent::with_status(ExtractionStatus::Error, reason),
    };

    let doc_xml = match read_entry_bounded(
        &mut archive,
        "word/document.xml",
        file_size,
        limits,
        &mut total_read,
    ) {
        Ok(Some(xml)) => xml,
        Ok(None) => {
            return ExtractedContent::with_status(
                ExtractionStatus::Error,
                "missing word/document.xml inside docx archive",
            );
        }
        Err(reason) => return ExtractedContent::with_status(ExtractionStatus::Error, reason),
    };

    match extract_xml_text_nodes(&doc_xml, &["t"], limits.max_text_bytes, deadline) {
        Ok(text) => ExtractedContent::from_text(text, title, Some("UTF-8".to_string()), limits),
        Err(reason) if reason == "timeout" => {
            ExtractedContent::with_status(ExtractionStatus::Timeout, "docx extraction timed out")
        }
        Err(reason) => ExtractedContent::with_status(ExtractionStatus::Error, reason),
    }
}
