//! Core domain models shared across scanner, extractor, classifier, organizer, and storage.

pub mod classification;
pub mod directory;
pub mod file;
pub mod plan;
pub mod transaction;

pub use classification::{
    ClassificationEvidence, ClassificationInput, ClassificationResult, ClassifierSource,
    ConfidenceTier, KeywordMatch,
};
pub use directory::{
    PagedResult, RootInfo, ScanItemFilter, ScanOptions, ScanSession, ScanSessionStatus, ScanWarning,
};
pub use file::{EntryType, FileAttributes, MoveUnitRole, ScanStatus, ScannedItem};
pub use plan::{
    ApprovedPlan, CollisionStrategy, OrganizationPlan, PlanItem, PlanOpType, PlanStatus,
    PlanningOptions, RESOURCES_TOPIC_KEY, TopicGroupSummary, UserOverride,
};
pub use transaction::{
    ExecutionOptions, TransactionItemRecord, TransactionItemStatus, TransactionRecord,
    TransactionStatus, TransactionType, TransferMethod,
};
