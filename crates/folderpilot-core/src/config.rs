//! Application configuration and confirmed ADR defaults.

use crate::error::CoreError;
use serde::{Deserialize, Serialize};

/// Move unit policy for directory handling during planning (ADR-01).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum MoveUnitMode {
    /// Keep project/bundle folders atomic and flatten general dump folders.
    #[default]
    SmartUnit,
    /// Keep top-level directories intact as single units.
    PreserveFolders,
    /// Flatten regular subdirectories (with warnings for protected project markers).
    FlattenAll,
}

/// Behavior when re-running on an already organized root directory (ADR-02).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum RerunMode {
    /// Keep existing numbered topic folders and classify only new/eligible entries.
    #[default]
    Incremental,
    /// Re-analyze all existing managed folders as well.
    FullReorganize,
}

/// Default placement action for `Medium` confidence items in Preview (ADR-06).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum MediumDefaultAction {
    /// Place into the predicted topic folder with a "review needed" warning badge.
    #[default]
    TopicWithWarning,
    /// Keep `Medium` items in `00. Resources` until the user opts in.
    KeepInResources,
}

/// File integrity verification strictness (AMB-05).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum IntegrityMode {
    /// Same-volume rename verifies size+mtime+file_id; cross-volume always verifies full BLAKE3.
    #[default]
    Balanced,
    /// Always compute full BLAKE3 hashes before and after every file move.
    Paranoid,
}

/// Supported UI languages (ADR-14).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum LanguageMode {
    /// Korean (default).
    #[serde(rename = "ko-KR")]
    #[default]
    KoKr,
    /// English.
    #[serde(rename = "en-US")]
    EnUs,
}

/// Supported UI color themes (ADR-14).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    /// Dark explorer theme (default).
    #[default]
    Dark,
    /// Light theme.
    Light,
    /// Follow OS preference.
    System,
}

/// Confidence score cutoffs for classification tiers (ADR-06).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClassificationThresholds {
    /// Minimum score (`0.0..=1.0`) for `High` confidence.
    pub high: f64,
    /// Minimum score (`0.0..=1.0`) for `Medium` confidence.
    pub medium: f64,
}

impl Default for ClassificationThresholds {
    fn default() -> Self {
        Self {
            high: 0.72,
            medium: 0.45,
        }
    }
}

/// Persisted application settings reflecting all confirmed architectural defaults.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    /// Score cutoffs for `High` and `Medium` confidence tiers.
    pub classification_thresholds: ClassificationThresholds,
    /// Preview default placement for `Medium` confidence items.
    pub medium_default_action: MediumDefaultAction,
    /// Directory move unit policy.
    pub move_unit_mode: MoveUnitMode,
    /// Re-run behavior on already organized folders.
    pub rerun_mode: RerunMode,
    /// Whether `00. Resources/` contents are included as re-classification candidates on incremental re-runs (ADR-02).
    pub reclassify_resources_on_rerun: bool,
    /// Whether newly emptied directories are proposed for removal (and restored on Undo) (ADR-03).
    pub remove_empty_dirs: bool,
    /// Integrity verification mode (AMB-05).
    pub integrity_mode: IntegrityMode,
    /// Glob patterns excluded during scanning.
    pub exclude_patterns: Vec<String>,
    /// Whether hidden files are included in scans.
    pub include_hidden: bool,
    /// Active UI language (`ko-KR` default, `en-US` secondary).
    pub ui_language: LanguageMode,
    /// Active UI theme (`dark` default).
    pub ui_theme: ThemeMode,
    /// Optional AI integration toggle (always `false` by default).
    pub ai_enabled: bool,
    /// Optional path to a user-selected Markdown (`.md`) file describing custom organization rules.
    #[serde(default)]
    pub rules_md_path: Option<String>,
    /// Optional cap on the number of top-level classification topic folders (`None` = unlimited).
    #[serde(default)]
    pub max_top_level_topics: Option<usize>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            classification_thresholds: ClassificationThresholds::default(),
            medium_default_action: MediumDefaultAction::TopicWithWarning,
            move_unit_mode: MoveUnitMode::SmartUnit,
            rerun_mode: RerunMode::Incremental,
            reclassify_resources_on_rerun: true,
            remove_empty_dirs: true,
            integrity_mode: IntegrityMode::Balanced,
            exclude_patterns: vec![
                "node_modules".to_string(),
                "target".to_string(),
                ".git".to_string(),
            ],
            include_hidden: false,
            ui_language: LanguageMode::KoKr,
            ui_theme: ThemeMode::Dark,
            ai_enabled: false,
            rules_md_path: None,
            max_top_level_topics: None,
        }
    }
}

impl AppSettings {
    /// Validates setting ranges before persisting to SQLite.
    ///
    /// # Errors
    /// Returns [`CoreError::InvalidConfig`] when thresholds are out of bounds or inverted.
    pub fn validate(&self) -> Result<(), CoreError> {
        let high = self.classification_thresholds.high;
        let medium = self.classification_thresholds.medium;

        if !(0.0..=1.0).contains(&high) || !(0.0..=1.0).contains(&medium) {
            return Err(CoreError::InvalidConfig {
                reason: "confidence thresholds must be between 0.0 and 1.0".to_string(),
            });
        }
        if medium >= high {
            return Err(CoreError::InvalidConfig {
                reason: "medium threshold must be strictly lower than high threshold".to_string(),
            });
        }
        if let Some(limit) = self.max_top_level_topics
            && limit == 0
        {
            return Err(CoreError::InvalidConfig {
                reason: "max_top_level_topics must be at least 1".to_string(),
            });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_confirmed_adrs() {
        let s = AppSettings::default();
        assert_eq!(s.move_unit_mode, MoveUnitMode::SmartUnit);
        assert_eq!(s.rerun_mode, RerunMode::Incremental);
        assert!(s.reclassify_resources_on_rerun);
        assert!(s.remove_empty_dirs);
        assert_eq!(s.integrity_mode, IntegrityMode::Balanced);
        assert_eq!(
            s.medium_default_action,
            MediumDefaultAction::TopicWithWarning
        );
        assert_eq!(s.ui_language, LanguageMode::KoKr);
        assert_eq!(s.ui_theme, ThemeMode::Dark);
        assert!(!s.ai_enabled);
        assert!(s.validate().is_ok());
    }

    #[test]
    fn invalid_thresholds_are_rejected() {
        let mut s = AppSettings {
            classification_thresholds: ClassificationThresholds {
                high: 0.4,
                medium: 0.5,
            },
            ..Default::default()
        };
        assert_eq!(s.validate().err().map(|e| e.code()), Some("INVALID_CONFIG"));

        s.classification_thresholds = ClassificationThresholds {
            high: 1.2,
            medium: 0.3,
        };
        assert!(s.validate().is_err());
    }
}
