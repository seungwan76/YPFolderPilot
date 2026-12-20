//! PDF text-layer extractor using pure-Rust MIT-licensed `lopdf`.

use crate::extractor::{ExtractedContent, ExtractionLimits, ExtractionStatus};
use lopdf::Document;
use std::{path::Path, time::Instant};

/// Extracts up to `limits.max_pdf_pages` pages from a PDF file.
///
/// Image-only (scanned) PDFs return [`ExtractionStatus::NoText`].
/// Encrypted/password-protected PDFs return [`ExtractionStatus::Encrypted`].
pub fn extract_pdf(path: &Path, limits: &ExtractionLimits, deadline: Instant) -> ExtractedContent {
    let doc = match Document::load(path) {
        Ok(d) => d,
        Err(err) => {
            let msg = err.to_string();
            let lower = msg.to_ascii_lowercase();
            if lower.contains("encrypt") || lower.contains("password") {
                return ExtractedContent::with_status(ExtractionStatus::Encrypted, msg);
            }
            return ExtractedContent::with_status(ExtractionStatus::Error, msg);
        }
    };

    if doc.is_encrypted() {
        return ExtractedContent::with_status(
            ExtractionStatus::Encrypted,
            "pdf document is encrypted or password-protected",
        );
    }

    let pages = doc.get_pages();
    if pages.is_empty() {
        return ExtractedContent::no_text("pdf contains no pages");
    }

    let mut page_nums: Vec<u32> = pages.keys().copied().collect();
    page_nums.sort_unstable();

    let mut combined = String::new();
    for page_num in page_nums.into_iter().take(limits.max_pdf_pages) {
        if Instant::now() > deadline {
            return ExtractedContent::with_status(
                ExtractionStatus::Timeout,
                "pdf extraction timed out",
            );
        }
        if combined.len() >= limits.max_text_bytes {
            break;
        }
        if let Ok(page_text) = doc.extract_text(&[page_num]) {
            let trimmed = page_text.trim();
            if !trimmed.is_empty() {
                combined.push_str(trimmed);
                combined.push('\n');
            }
        }
    }

    if combined.trim().is_empty() {
        return ExtractedContent::no_text("pdf contains no extractable text (possibly scanned)");
    }

    ExtractedContent::from_text(combined, None, Some("PDF".to_string()), limits)
}
