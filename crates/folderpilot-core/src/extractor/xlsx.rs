//! Excel (`.xlsx`) OpenXML content extractor.

use crate::extractor::{
    ExtractedContent, ExtractionLimits, ExtractionStatus,
    office_zip::{extract_xml_text_nodes, open_office_archive, read_entry_bounded},
};
use quick_xml::{Reader, events::Event};
use std::{path::Path, time::Instant};

/// Extracts worksheet names and string table values from `.xlsx` files.
pub fn extract_xlsx(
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
    let mut parts = Vec::new();
    let mut title = None;

    if let Ok(Some(wb_xml)) = read_entry_bounded(
        &mut archive,
        "xl/workbook.xml",
        file_size,
        limits,
        &mut total_read,
    ) {
        let sheet_names = extract_sheet_names(&wb_xml);
        if !sheet_names.is_empty() {
            title = Some(sheet_names.join(" "));
            parts.push(sheet_names.join(" "));
        }
    }

    match read_entry_bounded(
        &mut archive,
        "xl/sharedStrings.xml",
        file_size,
        limits,
        &mut total_read,
    ) {
        Ok(Some(ss_xml)) => {
            match extract_xml_text_nodes(&ss_xml, &["t"], limits.max_text_bytes, deadline) {
                Ok(text) => {
                    if !text.is_empty() {
                        parts.push(text);
                    }
                }
                Err(reason) if reason == "timeout" => {
                    return ExtractedContent::with_status(
                        ExtractionStatus::Timeout,
                        "xlsx extraction timed out",
                    );
                }
                Err(reason) => {
                    return ExtractedContent::with_status(ExtractionStatus::Error, reason);
                }
            }
        }
        Ok(None) => {}
        Err(reason) => return ExtractedContent::with_status(ExtractionStatus::Error, reason),
    }

    // Also collect inline strings from the first sheet when sharedStrings.xml is absent.
    if parts.len() <= 1
        && let Ok(Some(sheet_xml)) = read_entry_bounded(
            &mut archive,
            "xl/worksheets/sheet1.xml",
            file_size,
            limits,
            &mut total_read,
        )
        && let Ok(inline) =
            extract_xml_text_nodes(&sheet_xml, &["t"], limits.max_text_bytes, deadline)
        && !inline.is_empty()
    {
        parts.push(inline);
    }

    ExtractedContent::from_text(parts.join("\n"), title, Some("UTF-8".to_string()), limits)
}

fn extract_sheet_names(workbook_xml: &str) -> Vec<String> {
    let mut reader = Reader::from_str(workbook_xml);
    let mut names = Vec::new();
    loop {
        match reader.read_event() {
            Ok(Event::Empty(e)) | Ok(Event::Start(e)) => {
                let raw_name = e.name();
                let local = match raw_name.as_ref().iter().position(|&b| b == b':') {
                    Some(i) => &raw_name.as_ref()[i + 1..],
                    None => raw_name.as_ref(),
                };
                if local == b"sheet" {
                    for attr in e.attributes().flatten() {
                        if attr.key.as_ref() == b"name"
                            && let Ok(val) = attr.unescape_value()
                        {
                            names.push(val.into_owned());
                        }
                    }
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    names
}
