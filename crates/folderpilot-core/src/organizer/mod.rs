//! Topic grouping, Windows-safe folder naming, and read-only organization planning.

pub mod grouping;
pub mod naming;
pub mod planning;

pub use grouping::{GroupedAssignment, GroupingOutput, group_items};
pub use naming::{
    LONG_PATH_WARNING_THRESHOLD, allocate_unique_folder_name, check_long_path, format_topic_folder,
    numbering_width, parse_managed_folder_number, sanitize_windows_name,
};
pub use planning::{build_organization_plan, compute_plan_hash};
