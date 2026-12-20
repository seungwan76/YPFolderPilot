//! Document and source code content extraction engine with strict safety guards.

pub mod docx;
pub mod encoding;
pub mod exif;
pub mod office_zip;
pub mod pdf;
pub mod pptx;
pub mod source_code;
pub mod text;
pub mod xlsx;

pub use exif::{
    ExifDate, extract_exif_date, extract_exif_date_from_bytes, is_exif_media_extension,
};

use crate::{
    cancel::CancelToken,
    events::{JobPhase, ProgressEvent, ProgressSink},
    models::ScannedItem,
    platform::windows,
};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant},
};

/// Bump this string whenever extractor logic changes to invalidate `extraction_cache`.
pub const EXTRACTOR_VERSION: &str = "1.0.0";

/// Initial 20 supported extensions (Master Prompt §6.4).
pub const SUPPORTED_EXTENSIONS: &[&str] = &[
    "pdf", "docx", "xlsx", "pptx", "txt", "md", "csv", "c", "h", "cpp", "hpp", "rs", "py", "json",
    "xml", "yaml", "yml", "ini", "html", "htm",
];

/// Configurable safety limits protecting memory and latency during extraction.
#[derive(Debug, Clone, Copy)]
pub struct ExtractionLimits {
    /// Maximum source file size in bytes eligible for extraction (default: 50 MB).
    pub max_file_bytes: u64,
    /// Maximum extracted text size in bytes (default: 200 KB).
    pub max_text_bytes: usize,
    /// Soft per-file parse timeout (default: 5 s).
    pub per_file_timeout: Duration,
    /// Maximum number of PDF pages inspected per file (default: 50).
    pub max_pdf_pages: usize,
    /// Maximum rows sampled from `.csv` files (default: 200).
    pub max_csv_rows: usize,
    /// Absolute ceiling for decompressed ZIP XML reads (default: 250 MB).
    pub max_zip_uncompressed_bytes: u64,
    /// Maximum compression expansion ratio allowed for Office ZIP archives (default: 50x).
    pub max_zip_ratio: u64,
}

impl Default for ExtractionLimits {
    fn default() -> Self {
        Self {
            max_file_bytes: 50 * 1024 * 1024,
            max_text_bytes: 200 * 1024,
            per_file_timeout: Duration::from_secs(5),
            max_pdf_pages: 50,
            max_csv_rows: 200,
            max_zip_uncompressed_bytes: 250 * 1024 * 1024,
            max_zip_ratio: 50,
        }
    }
}

/// Outcome state recorded in `file_metadata.extraction_status` and `extraction_cache`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ExtractionStatus {
    /// Text was extracted successfully.
    Ok,
    /// File extension is not in the supported 20-extension list.
    Unsupported,
    /// File parsed cleanly but contained no extractable text (e.g. empty file or scanned PDF).
    NoText,
    /// File exceeded `max_file_bytes`.
    TooLarge,
    /// Extraction exceeded `per_file_timeout`.
    Timeout,
    /// Document is encrypted or password-protected.
    Encrypted,
    /// File was corrupt, disguised binary, zip-bomb suspected, or parser panicked.
    Error,
}

impl ExtractionStatus {
    /// Returns the uppercase SQLite storage string.
    #[must_use]
    pub fn as_db_str(self) -> &'static str {
        match self {
            Self::Ok => "OK",
            Self::Unsupported => "UNSUPPORTED",
            Self::NoText => "NO_TEXT",
            Self::TooLarge => "TOO_LARGE",
            Self::Timeout => "TIMEOUT",
            Self::Encrypted => "ENCRYPTED",
            Self::Error => "ERROR",
        }
    }

    /// Parses a SQLite storage string back into [`ExtractionStatus`].
    #[must_use]
    pub fn from_db_str(raw: &str) -> Self {
        match raw {
            "OK" => Self::Ok,
            "UNSUPPORTED" => Self::Unsupported,
            "NO_TEXT" => Self::NoText,
            "TOO_LARGE" => Self::TooLarge,
            "TIMEOUT" => Self::Timeout,
            "ENCRYPTED" => Self::Encrypted,
            _ => Self::Error,
        }
    }
}

/// Result produced for a single file by [`extract_file`].
#[derive(Debug, Clone)]
pub struct ExtractedContent {
    /// Final extraction status.
    pub status: ExtractionStatus,
    /// Optional document title / heading extracted separately for higher weighting.
    pub title: Option<String>,
    /// Extracted normalized text (truncated to `max_text_bytes`).
    pub text: String,
    /// Character count of `text`.
    pub char_len: usize,
    /// Detected source encoding name (for text-based files).
    pub encoding: Option<String>,
    /// Non-fatal failure reason when status is not `Ok`.
    pub error: Option<String>,
    /// Lightweight preview/summary hash (`blake3` hex) of extracted text.
    pub summary_hash: Option<String>,
}

impl ExtractedContent {
    /// Builds a successful extraction result (converting empty text to [`ExtractionStatus::NoText`]).
    #[must_use]
    pub fn from_text(
        raw_text: String,
        title: Option<String>,
        encoding: Option<String>,
        limits: &ExtractionLimits,
    ) -> Self {
        let trimmed = truncate_utf8_bytes(raw_text.trim(), limits.max_text_bytes);
        if trimmed.is_empty() && title.as_deref().is_none_or(|t| t.trim().is_empty()) {
            return Self::no_text("no extractable text found");
        }
        let hash = blake3::hash(trimmed.as_bytes()).to_hex().to_string();
        let char_len = trimmed.chars().count();
        Self {
            status: ExtractionStatus::Ok,
            title: title
                .map(|t| truncate_utf8_bytes(t.trim(), 512))
                .filter(|t| !t.is_empty()),
            text: trimmed,
            char_len,
            encoding,
            error: None,
            summary_hash: Some(hash),
        }
    }

    /// Builds a non-fatal status result with no text.
    #[must_use]
    pub fn with_status(status: ExtractionStatus, reason: impl Into<String>) -> Self {
        Self {
            status,
            title: None,
            text: String::new(),
            char_len: 0,
            encoding: None,
            error: Some(reason.into()),
            summary_hash: None,
        }
    }

    /// Builds a [`ExtractionStatus::NoText`] result.
    #[must_use]
    pub fn no_text(reason: impl Into<String>) -> Self {
        Self::with_status(ExtractionStatus::NoText, reason)
    }
}

/// Returns `true` if `extension` (lowercase, without leading dot) is supported.
#[must_use]
pub fn is_supported_extension(extension: &str) -> bool {
    let lower = extension.to_ascii_lowercase();
    SUPPORTED_EXTENSIONS.contains(&lower.as_str())
}

/// Truncates `input` at a valid UTF-8 character boundary no larger than `max_bytes`.
#[must_use]
pub fn truncate_utf8_bytes(input: &str, max_bytes: usize) -> String {
    if input.len() <= max_bytes {
        return input.to_string();
    }
    let mut end = max_bytes;
    while end > 0 && !input.is_char_boundary(end) {
        end -= 1;
    }
    input[..end].to_string()
}

/// Extracts content from a single file with size, timeout, and panic-isolation guards.
///
/// Never panics and never returns `Err` for corrupt/unsupported files; instead returns
/// an [`ExtractedContent`] with the appropriate [`ExtractionStatus`].
#[must_use]
pub fn extract_file(path: &Path, limits: &ExtractionLimits) -> ExtractedContent {
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();

    if !is_supported_extension(&ext) {
        return ExtractedContent::with_status(
            ExtractionStatus::Unsupported,
            format!("extension '.{ext}' is not supported for content extraction"),
        );
    }

    let extended = windows::to_extended_path(path);
    let meta = match std::fs::metadata(&extended) {
        Ok(m) => m,
        Err(err) => {
            return ExtractedContent::with_status(ExtractionStatus::Error, err.to_string());
        }
    };

    if meta.len() == 0 {
        return ExtractedContent::no_text("empty file (0 bytes)");
    }

    if meta.len() > limits.max_file_bytes {
        return ExtractedContent::with_status(
            ExtractionStatus::TooLarge,
            format!(
                "file size {} bytes exceeds limit {} bytes",
                meta.len(),
                limits.max_file_bytes
            ),
        );
    }

    let deadline = Instant::now() + limits.per_file_timeout;
    let file_size = meta.len();

    let guarded = catch_unwind(AssertUnwindSafe(|| match ext.as_str() {
        "pdf" => pdf::extract_pdf(&extended, limits, deadline),
        "docx" => docx::extract_docx(&extended, file_size, limits, deadline),
        "xlsx" => xlsx::extract_xlsx(&extended, file_size, limits, deadline),
        "pptx" => pptx::extract_pptx(&extended, file_size, limits, deadline),
        "txt" | "md" | "ini" => text::extract_plain_text(&extended, limits, deadline),
        "csv" => text::extract_csv(&extended, limits, deadline),
        "html" | "htm" => text::extract_html(&extended, limits, deadline),
        "c" | "h" | "cpp" | "hpp" | "rs" | "py" => {
            source_code::extract_source_code(&extended, &ext, limits, deadline)
        }
        "json" => source_code::extract_json(&extended, limits, deadline),
        "xml" => source_code::extract_xml(&extended, limits, deadline),
        "yaml" | "yml" => source_code::extract_yaml(&extended, limits, deadline),
        _ => ExtractedContent::with_status(
            ExtractionStatus::Unsupported,
            format!("extension '.{ext}' is not supported"),
        ),
    }));

    match guarded {
        Ok(content) => {
            if Instant::now() > deadline && content.status == ExtractionStatus::Error {
                ExtractedContent::with_status(ExtractionStatus::Timeout, "extraction timed out")
            } else {
                content
            }
        }
        Err(_) => ExtractedContent::with_status(
            ExtractionStatus::Error,
            "parser panicked while extracting content (isolated safely)",
        ),
    }
}

/// Result pairing a scanned item ID with its extraction outcome.
#[derive(Debug, Clone)]
pub struct ItemExtraction {
    /// Corresponding `file_metadata.id`.
    pub file_meta_id: String,
    /// Relative path (for diagnostics/progress).
    pub relative_path: String,
    /// Extracted content and status.
    pub content: ExtractedContent,
}

/// Extracts content across a slice of scanned items in parallel using a bounded worker pool.
#[must_use]
pub fn extract_batch(
    job_id: &str,
    items: &[ScannedItem],
    limits: &ExtractionLimits,
    cancel: &CancelToken,
    progress: &dyn ProgressSink,
) -> Vec<ItemExtraction> {
    let total = items.len() as u64;
    if total == 0 {
        return Vec::new();
    }

    let processed = AtomicU64::new(0);
    let results: Vec<Option<ItemExtraction>> = items
        .par_iter()
        .map(|item| {
            if cancel.is_cancelled() {
                return None;
            }
            let content = extract_file(Path::new(&item.absolute_path), limits);
            let done = processed.fetch_add(1, Ordering::Relaxed) + 1;
            if done == 1 || done == total || done.is_multiple_of(10) {
                let percent = (done as f32 / total as f32) * 100.0;
                progress.on_progress(ProgressEvent {
                    job_id: job_id.to_string(),
                    phase: JobPhase::Extracting,
                    current: done,
                    total,
                    percent,
                    message: format!("Extracting content {done}/{total}"),
                    current_item: Some(item.relative_path.clone()),
                });
            }
            Some(ItemExtraction {
                file_meta_id: item.id.clone(),
                relative_path: item.relative_path.clone(),
                content,
            })
        })
        .collect();

    results.into_iter().flatten().collect()
}
