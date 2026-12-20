//! Confidence calibration mapping scores to discrete tiers with extraction-quality caps.

use crate::{
    config::ClassificationThresholds, extractor::ExtractionStatus, models::ConfidenceTier,
};

/// Maps a raw score (`0.0..=1.0`) to a [`ConfidenceTier`], capping at `Medium` when content
/// extraction did not succeed (`Unsupported`, `NoText`, `Error`, `TooLarge`, `Timeout`, `Encrypted`).
#[must_use]
pub fn calibrate_tier(
    score: f64,
    thresholds: ClassificationThresholds,
    extraction_status: ExtractionStatus,
    is_atomic_folder: bool,
) -> ConfidenceTier {
    if score <= 0.0 {
        return ConfidenceTier::Unclassified;
    }

    let raw_tier = if score >= thresholds.high {
        ConfidenceTier::High
    } else if score >= thresholds.medium {
        ConfidenceTier::Medium
    } else {
        ConfidenceTier::Low
    };

    // Per `docs/classification-algorithm.md` §3: files without extracted text cannot exceed Medium.
    if !is_atomic_folder
        && extraction_status != ExtractionStatus::Ok
        && raw_tier == ConfidenceTier::High
    {
        return ConfidenceTier::Medium;
    }

    raw_tier
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caps_unextracted_files_at_medium() {
        let th = ClassificationThresholds::default();
        assert_eq!(
            calibrate_tier(0.85, th, ExtractionStatus::Ok, false),
            ConfidenceTier::High
        );
        assert_eq!(
            calibrate_tier(0.85, th, ExtractionStatus::Unsupported, false),
            ConfidenceTier::Medium
        );
        assert_eq!(
            calibrate_tier(0.85, th, ExtractionStatus::NoText, false),
            ConfidenceTier::Medium
        );
        assert_eq!(
            calibrate_tier(0.85, th, ExtractionStatus::Unsupported, true),
            ConfidenceTier::High
        );
        assert_eq!(
            calibrate_tier(0.20, th, ExtractionStatus::Ok, false),
            ConfidenceTier::Low
        );
    }
}
