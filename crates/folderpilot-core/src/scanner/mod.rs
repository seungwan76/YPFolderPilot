//! Recursive directory scanner, metadata collector, and move-unit detector.

pub mod directory;
pub mod unit_detector;

pub use directory::{ScanOutput, scan_directory, validate_root};
pub use unit_detector::{
    RESOURCES_FOLDER_NAME, detect_project_markers, has_organized_subfolders,
    is_generic_dump_folder, is_managed_folder, is_managed_topic_folder, is_protected_system_name,
    is_resources_folder, matches_exclude_pattern,
};
