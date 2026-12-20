//! FolderPilot Core Engine.
//!
//! This library crate contains all domain models, configuration, error types,
//! progress/cancellation abstractions, and SQLite storage logic.
//!
//! **Architectural invariant:** `folderpilot-core` MUST remain completely
//! independent of Tauri, React, WebView, and frontend frameworks.

pub mod cancel;
pub mod classifier;
pub mod config;
pub mod error;
pub mod events;
pub mod extractor;
pub mod models;
pub mod organizer;
pub mod platform;
pub mod scanner;
pub mod storage;
pub mod transaction;

/// Application display name.
pub const APP_NAME: &str = "FolderPilot";

/// Current semantic version of the core engine crate.
pub const CORE_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Returns an RFC 3339 formatted UTC timestamp string.
pub(crate) fn utc_now_rfc3339() -> String {
    time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap_or_else(|_| "1970-01-01T00:00:00Z".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn core_metadata_is_populated() {
        assert_eq!(APP_NAME, "FolderPilot");
        assert!(!CORE_VERSION.is_empty());
        assert!(utc_now_rfc3339().contains('T'));
    }
}
