//! Classification results, confidence tiers, and explainable evidence models.

use crate::{extractor::ExtractionStatus, models::ScannedItem};
use serde::{Deserialize, Serialize};

/// Discrete confidence tier mapped from a normalized score (`0.0..=1.0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ConfidenceTier {
    /// No reliable signal found (kept in `00. Resources`).
    Unclassified,
    /// Weak signal below `medium` cutoff (kept in `00. Resources`).
    Low,
    /// Moderate signal; placed in topic folder with warning badge or kept per ADR-06 setting.
    Medium,
    /// Strong multi-signal match.
    High,
}

impl ConfidenceTier {
    /// Returns the uppercase SQLite storage string.
    #[must_use]
    pub fn as_db_str(self) -> &'static str {
        match self {
            Self::High => "HIGH",
            Self::Medium => "MEDIUM",
            Self::Low => "LOW",
            Self::Unclassified => "UNCLASSIFIED",
        }
    }

    /// Parses a SQLite storage string back into [`ConfidenceTier`].
    #[must_use]
    pub fn from_db_str(raw: &str) -> Self {
        match raw {
            "HIGH" => Self::High,
            "MEDIUM" => Self::Medium,
            "LOW" => Self::Low,
            _ => Self::Unclassified,
        }
    }
}

/// Origin algorithm that produced a classification assignment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ClassifierSource {
    /// Matched built-in or custom offline seed taxonomy.
    Taxonomy,
    /// Grouped by local same-stem / TF-IDF cosine similarity clustering.
    Cluster,
    /// Combined taxonomy and cluster evidence.
    LocalHybrid,
    /// Optional Phase 10 AI provider (never enabled by default).
    AiOptional,
}

impl ClassifierSource {
    /// Returns the uppercase SQLite storage string.
    #[must_use]
    pub fn as_db_str(self) -> &'static str {
        match self {
            Self::Taxonomy => "TAXONOMY",
            Self::Cluster => "CLUSTER",
            Self::LocalHybrid => "LOCAL_HYBRID",
            Self::AiOptional => "AI_OPTIONAL",
        }
    }

    /// Parses a SQLite storage string back into [`ClassifierSource`].
    #[must_use]
    pub fn from_db_str(raw: &str) -> Self {
        match raw {
            "TAXONOMY" => Self::Taxonomy,
            "CLUSTER" => Self::Cluster,
            "AI_OPTIONAL" => Self::AiOptional,
            _ => Self::LocalHybrid,
        }
    }
}

/// Single keyword contribution explaining why an item matched a topic.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeywordMatch {
    /// Matched normalized token.
    pub term: String,
    /// Source field (`"filename"`, `"title"`, `"parent_dir"`, `"content"`, `"extension"`).
    pub field: String,
    /// Normalized contribution score.
    pub contribution: f64,
}

/// Explainable evidence persisted as `classification_results.evidence_json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClassificationEvidence {
    /// Dominant source algorithm.
    pub source: ClassifierSource,
    /// Top matched keywords and field contributions.
    pub matched_keywords: Vec<KeywordMatch>,
    /// Related sibling/peer relative paths supporting grouping.
    pub similar_items: Vec<String>,
    /// Extraction status observed for this item.
    pub extraction_status: String,
    /// Human-readable summary explaining the classification decision.
    pub decision_reason: String,
    /// Optional suggested destination filename produced by a rename template rule (e.g. EXIF date prefix).
    #[serde(default)]
    pub suggested_filename: Option<String>,
}

/// Classification outcome for a single eligible move unit (`MoveTarget` or `AtomicFolder`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClassificationResult {
    /// Unique record ID (`cl_<uuidv7>`).
    pub id: String,
    /// Owning scan session ID.
    pub session_id: String,
    /// Corresponding `file_metadata.id`.
    pub file_meta_id: String,
    /// Normalized topic key (`None` when unclassified).
    pub topic_key: Option<String>,
    /// Display topic name (e.g. `"Embedded Linux"` or `"Reports"`).
    pub topic_label: Option<String>,
    /// Confidence score in `0.0..=1.0`.
    pub confidence_score: f64,
    /// Discrete confidence tier.
    pub confidence_tier: ConfidenceTier,
    /// Classifier source label.
    pub classifier_source: ClassifierSource,
    /// Structured explainability payload.
    pub evidence: ClassificationEvidence,
    /// Classification timestamp (RFC 3339 UTC).
    pub classified_at: String,
}

/// Prepared input record consumed by the classification engine.
#[derive(Debug, Clone)]
pub struct ClassificationInput {
    /// Scanned item metadata (`MoveTarget` or `AtomicFolder`).
    pub item: ScannedItem,
    /// Optional document title (Markdown H1, HTML `<title>`, DOCX title, XLSX sheet names).
    pub title: Option<String>,
    /// Optional extracted content text (or atomic folder summary).
    pub content_text: Option<String>,
    /// Extraction outcome status.
    pub extraction_status: ExtractionStatus,
}
