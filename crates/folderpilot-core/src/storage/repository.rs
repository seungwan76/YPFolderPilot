//! Repository helpers for persisted settings.

use crate::{config::AppSettings, error::CoreError, storage::Database, utc_now_rfc3339};
use rusqlite::OptionalExtension;
use serde::{Serialize, de::DeserializeOwned};

const KEY_THRESHOLDS: &str = "classification.thresholds";
const KEY_MEDIUM_ACTION: &str = "classification.medium_default_action";
const KEY_MOVE_UNIT: &str = "organizer.move_unit_mode";
const KEY_RERUN_MODE: &str = "organizer.rerun_mode";
const KEY_RECLASSIFY_RESOURCES: &str = "organizer.reclassify_resources_on_rerun";
const KEY_REMOVE_EMPTY_DIRS: &str = "organizer.remove_empty_dirs";
const KEY_INTEGRITY_MODE: &str = "integrity.mode";
const KEY_EXCLUDE_PATTERNS: &str = "scanner.exclude_patterns";
const KEY_INCLUDE_HIDDEN: &str = "scanner.include_hidden";
const KEY_UI_LANGUAGE: &str = "ui.language";
const KEY_UI_THEME: &str = "ui.theme";
const KEY_AI_ENABLED: &str = "ai.enabled";
const KEY_RULES_MD_PATH: &str = "rules.md_path";
const KEY_MAX_TOP_LEVEL_TOPICS: &str = "organizer.max_top_level_topics";

/// SQLite-backed repository for [`AppSettings`].
pub struct SettingsRepository<'a> {
    db: &'a Database,
}

impl<'a> SettingsRepository<'a> {
    /// Creates a new repository bound to an open [`Database`].
    #[must_use]
    pub fn new(db: &'a Database) -> Self {
        Self { db }
    }

    /// Loads all application settings, falling back to confirmed ADR defaults for unset keys.
    ///
    /// # Errors
    /// Returns [`CoreError::Database`] or [`CoreError::Serialization`] on storage failures.
    pub fn load(&self) -> Result<AppSettings, CoreError> {
        let defaults = AppSettings::default();
        Ok(AppSettings {
            classification_thresholds: self
                .get_json(KEY_THRESHOLDS)?
                .unwrap_or(defaults.classification_thresholds),
            medium_default_action: self
                .get_json(KEY_MEDIUM_ACTION)?
                .unwrap_or(defaults.medium_default_action),
            move_unit_mode: self
                .get_json(KEY_MOVE_UNIT)?
                .unwrap_or(defaults.move_unit_mode),
            rerun_mode: self
                .get_json(KEY_RERUN_MODE)?
                .unwrap_or(defaults.rerun_mode),
            reclassify_resources_on_rerun: self
                .get_json(KEY_RECLASSIFY_RESOURCES)?
                .unwrap_or(defaults.reclassify_resources_on_rerun),
            remove_empty_dirs: self
                .get_json(KEY_REMOVE_EMPTY_DIRS)?
                .unwrap_or(defaults.remove_empty_dirs),
            integrity_mode: self
                .get_json(KEY_INTEGRITY_MODE)?
                .unwrap_or(defaults.integrity_mode),
            exclude_patterns: self
                .get_json(KEY_EXCLUDE_PATTERNS)?
                .unwrap_or(defaults.exclude_patterns),
            include_hidden: self
                .get_json(KEY_INCLUDE_HIDDEN)?
                .unwrap_or(defaults.include_hidden),
            ui_language: self
                .get_json(KEY_UI_LANGUAGE)?
                .unwrap_or(defaults.ui_language),
            ui_theme: self.get_json(KEY_UI_THEME)?.unwrap_or(defaults.ui_theme),
            ai_enabled: self
                .get_json(KEY_AI_ENABLED)?
                .unwrap_or(defaults.ai_enabled),
            rules_md_path: self
                .get_json(KEY_RULES_MD_PATH)?
                .unwrap_or(defaults.rules_md_path),
            max_top_level_topics: self
                .get_json(KEY_MAX_TOP_LEVEL_TOPICS)?
                .unwrap_or(defaults.max_top_level_topics),
        })
    }

    /// Validates and saves all settings atomically inside a SQLite transaction.
    ///
    /// # Errors
    /// Returns [`CoreError::InvalidConfig`], [`CoreError::Database`], or [`CoreError::Serialization`].
    pub fn save(&self, settings: &AppSettings) -> Result<(), CoreError> {
        settings.validate()?;
        let now = utc_now_rfc3339();
        let conn = self.db.connection();
        let tx = conn.unchecked_transaction()?;

        upsert_json(
            &tx,
            KEY_THRESHOLDS,
            &settings.classification_thresholds,
            &now,
        )?;
        upsert_json(
            &tx,
            KEY_MEDIUM_ACTION,
            &settings.medium_default_action,
            &now,
        )?;
        upsert_json(&tx, KEY_MOVE_UNIT, &settings.move_unit_mode, &now)?;
        upsert_json(&tx, KEY_RERUN_MODE, &settings.rerun_mode, &now)?;
        upsert_json(
            &tx,
            KEY_RECLASSIFY_RESOURCES,
            &settings.reclassify_resources_on_rerun,
            &now,
        )?;
        upsert_json(
            &tx,
            KEY_REMOVE_EMPTY_DIRS,
            &settings.remove_empty_dirs,
            &now,
        )?;
        upsert_json(&tx, KEY_INTEGRITY_MODE, &settings.integrity_mode, &now)?;
        upsert_json(&tx, KEY_EXCLUDE_PATTERNS, &settings.exclude_patterns, &now)?;
        upsert_json(&tx, KEY_INCLUDE_HIDDEN, &settings.include_hidden, &now)?;
        upsert_json(&tx, KEY_UI_LANGUAGE, &settings.ui_language, &now)?;
        upsert_json(&tx, KEY_UI_THEME, &settings.ui_theme, &now)?;
        upsert_json(&tx, KEY_AI_ENABLED, &settings.ai_enabled, &now)?;
        upsert_json(&tx, KEY_RULES_MD_PATH, &settings.rules_md_path, &now)?;
        upsert_json(
            &tx,
            KEY_MAX_TOP_LEVEL_TOPICS,
            &settings.max_top_level_topics,
            &now,
        )?;

        tx.commit()?;
        Ok(())
    }

    fn get_json<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>, CoreError> {
        let raw: Option<String> = self
            .db
            .connection()
            .query_row(
                "SELECT value_json FROM settings WHERE key = ?1",
                [key],
                |row| row.get(0),
            )
            .optional()?;

        match raw {
            Some(json) => Ok(Some(serde_json::from_str(&json)?)),
            None => Ok(None),
        }
    }
}

fn upsert_json<T: Serialize>(
    conn: &rusqlite::Connection,
    key: &str,
    value: &T,
    updated_at: &str,
) -> Result<(), CoreError> {
    let json = serde_json::to_string(value)?;
    conn.execute(
        "INSERT INTO settings (key, value_json, updated_at)
         VALUES (?1, ?2, ?3)
         ON CONFLICT(key) DO UPDATE SET
            value_json = excluded.value_json,
            updated_at = excluded.updated_at",
        rusqlite::params![key, json, updated_at],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{IntegrityMode, LanguageMode, ThemeMode};

    #[test]
    fn settings_roundtrip_and_defaults() -> Result<(), Box<dyn std::error::Error>> {
        let db = Database::open_in_memory()?;
        let repo = SettingsRepository::new(&db);

        let initial = repo.load()?;
        assert_eq!(initial, AppSettings::default());

        let mut updated = initial;
        updated.reclassify_resources_on_rerun = false;
        updated.integrity_mode = IntegrityMode::Paranoid;
        updated.ui_language = LanguageMode::EnUs;
        updated.ui_theme = ThemeMode::Light;
        repo.save(&updated)?;

        let loaded = repo.load()?;
        assert!(!loaded.reclassify_resources_on_rerun);
        assert_eq!(loaded.integrity_mode, IntegrityMode::Paranoid);
        assert_eq!(loaded.ui_language, LanguageMode::EnUs);
        assert_eq!(loaded.ui_theme, ThemeMode::Light);
        Ok(())
    }
}
