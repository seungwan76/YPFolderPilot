//! Optional AI provider boundary (Phase 10 extension point).
//!
//! Disabled by default via [`NullAiProvider`]. External network providers must never be
//! invoked without explicit user consent (`requires_network() == true`).

use crate::error::CoreError;

/// Lightweight document summary passed to an optional AI provider.
#[derive(Debug, Clone)]
pub struct AiClassificationContext {
    /// Item identifier (`file_metadata.id`).
    pub file_meta_id: String,
    /// Display file or folder name.
    pub name: String,
    /// Optional compact keyword list (not raw document body).
    pub keywords: Vec<String>,
}

/// Optional topic hint returned by an AI provider.
#[derive(Debug, Clone)]
pub struct AiClassificationHint {
    /// Item identifier (`file_metadata.id`).
    pub file_meta_id: String,
    /// Suggested topic key.
    pub topic_key: String,
    /// Suggested display label.
    pub topic_label: String,
    /// Provider confidence (`0.0..=1.0`).
    pub confidence: f64,
}

/// Trait implemented by optional Local LLM or External AI API providers in Phase 10.
pub trait AiClassifierProvider: Send + Sync {
    /// Unique provider identifier.
    fn id(&self) -> &str;

    /// Returns `true` if calling this provider sends data over the network.
    fn requires_network(&self) -> bool;

    /// Suggests topic classifications for a batch of items.
    ///
    /// # Errors
    /// Returns [`CoreError::Classification`] on provider failures.
    fn classify_batch(
        &self,
        items: &[AiClassificationContext],
    ) -> Result<Vec<AiClassificationHint>, CoreError>;

    /// Suggests a concise human-readable folder name for a cluster's top terms.
    ///
    /// # Errors
    /// Returns [`CoreError::Classification`] on provider failures.
    fn suggest_topic_name(&self, cluster_terms: &[String]) -> Result<Option<String>, CoreError>;
}

/// Default offline no-op provider ensuring zero network or external AI dependency.
#[derive(Debug, Default, Clone, Copy)]
pub struct NullAiProvider;

impl AiClassifierProvider for NullAiProvider {
    fn id(&self) -> &str {
        "null"
    }

    fn requires_network(&self) -> bool {
        false
    }

    fn classify_batch(
        &self,
        _items: &[AiClassificationContext],
    ) -> Result<Vec<AiClassificationHint>, CoreError> {
        Ok(Vec::new())
    }

    fn suggest_topic_name(&self, _cluster_terms: &[String]) -> Result<Option<String>, CoreError> {
        Ok(None)
    }
}
