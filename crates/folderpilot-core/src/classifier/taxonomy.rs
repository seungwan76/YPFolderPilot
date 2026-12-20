//! Offline embedded seed taxonomy with optional custom JSON loading.

use crate::{error::CoreError, models::KeywordMatch};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const DEFAULT_TAXONOMY_JSON: &str = include_str!("taxonomy.default.json");

/// Weighted keyword entry in a taxonomy topic definition.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaxonomyKeyword {
    /// Normalized lowercase term (English or Korean).
    pub term: String,
    /// Relative keyword weight (e.g. `1.0` .. `1.7`).
    pub weight: f64,
}

/// Topic definition used by the local rule/keyword matching stage.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaxonomyTopic {
    /// Stable normalized identifier (e.g. `"embedded_linux"`).
    pub topic_key: String,
    /// English display name.
    pub display_name: String,
    /// Korean display name.
    pub display_name_ko: String,
    /// Weighted domain keywords.
    pub keywords: Vec<TaxonomyKeyword>,
    /// Auxiliary extension hints (never sufficient on their own).
    #[serde(default)]
    pub extensions_hint: Vec<String>,
    /// Optional unambiguous filename prefixes (e.g. `img_`, `kakaotalk_`, `screenshot`).
    #[serde(default)]
    pub filename_prefixes: Vec<String>,
    /// Optional unambiguous file extensions used only as a fallback when no keyword matched.
    #[serde(default)]
    pub always_extensions: Vec<String>,
    /// Minimum distinct keyword matches required before accepting a topic match.
    #[serde(default = "default_min_matches")]
    pub min_distinct_matches: usize,
}

fn default_min_matches() -> usize {
    2
}

/// Collection of offline taxonomy topics.
#[derive(Debug, Clone)]
pub struct SeedTaxonomy {
    /// Ordered list of active topic definitions.
    pub topics: Vec<TaxonomyTopic>,
}

/// Candidate taxonomy match produced for a single document.
#[derive(Debug, Clone)]
pub struct TaxonomyCandidate {
    /// Matched topic key.
    pub topic_key: String,
    /// Display name (Korean or English depending on UI preference/setting).
    pub display_name: String,
    /// Normalized confidence score (`0.0..=1.0`).
    pub score: f64,
    /// Field-level keyword evidence contributing to this match.
    pub matches: Vec<KeywordMatch>,
    /// Distinct keyword count matched.
    pub distinct_matches: usize,
}

impl SeedTaxonomy {
    /// Loads the embedded offline default taxonomy.
    ///
    /// # Errors
    /// Returns [`CoreError::Serialization`] only if the embedded JSON were malformed.
    pub fn load_default() -> Result<Self, CoreError> {
        Self::from_json(DEFAULT_TAXONOMY_JSON)
    }

    /// Parses a custom taxonomy JSON string.
    ///
    /// # Errors
    /// Returns [`CoreError::Serialization`] if the JSON does not match [`TaxonomyTopic`].
    pub fn from_json(json: &str) -> Result<Self, CoreError> {
        let mut topics: Vec<TaxonomyTopic> = serde_json::from_str(json)?;
        topics.sort_by(|a, b| a.topic_key.cmp(&b.topic_key));
        Ok(Self { topics })
    }

    /// Scores field-weighted token maps against every taxonomy topic and returns the best match.
    #[must_use]
    pub fn match_best(
        &self,
        field_tokens: &[(&'static str, f64, &BTreeMap<String, f64>)],
        extension: Option<&str>,
    ) -> Option<TaxonomyCandidate> {
        self.match_best_with_name(field_tokens, None, extension)
    }

    /// Scores field-weighted token maps, raw filename stem, and extension against every topic.
    #[must_use]
    pub fn match_best_with_name(
        &self,
        field_tokens: &[(&'static str, f64, &BTreeMap<String, f64>)],
        raw_filename_lower: Option<&str>,
        extension: Option<&str>,
    ) -> Option<TaxonomyCandidate> {
        let mut best: Option<TaxonomyCandidate> = None;
        let mut fallback_best: Option<TaxonomyCandidate> = None;

        for topic in &self.topics {
            let mut raw_sum = 0.0;
            let mut distinct_terms = 0usize;
            let mut has_strong_unique = false;
            let mut keyword_matches: Vec<KeywordMatch> = Vec::new();

            for kw in &topic.keywords {
                let term = kw.term.to_lowercase();
                let mut best_field_contrib = 0.0;
                let mut best_field = "";

                for &(field_name, field_weight, tokens) in field_tokens {
                    let tf = lookup_term_tf(tokens, &term, field_name);
                    if tf > 0.0 {
                        // Sublinear field boost prevents repeated body words from overwhelming filename signals.
                        let contrib = (1.0 + tf.ln()).max(1.0) * kw.weight * field_weight;
                        if contrib > best_field_contrib {
                            best_field_contrib = contrib;
                            best_field = field_name;
                        }
                    }
                }

                if best_field_contrib > 0.0 {
                    distinct_terms += 1;
                    if kw.weight >= 1.5
                        && (best_field == "filename"
                            || best_field == "title"
                            || best_field == "parent_dir")
                    {
                        has_strong_unique = true;
                    }
                    raw_sum += best_field_contrib;
                    keyword_matches.push(KeywordMatch {
                        term,
                        field: best_field.to_string(),
                        contribution: best_field_contrib,
                    });
                }
            }

            if distinct_terms == 0
                || (distinct_terms < topic.min_distinct_matches && !has_strong_unique)
            {
                // Unambiguous fallback for media/camera/installer/archive items when no purpose keyword matched.
                if let Some(fb) = match_unambiguous_fallback(topic, raw_filename_lower, extension) {
                    let replace_fb = match &fallback_best {
                        None => true,
                        Some(prev) => {
                            fb.score > prev.score + 1e-9
                                || ((fb.score - prev.score).abs() <= 1e-9
                                    && fb.topic_key < prev.topic_key)
                        }
                    };
                    if replace_fb {
                        fallback_best = Some(fb);
                    }
                }
                continue;
            }

            // Small auxiliary hint only when keywords already matched.
            if let Some(ext) = extension
                && topic
                    .extensions_hint
                    .iter()
                    .any(|h| h.eq_ignore_ascii_case(ext))
            {
                raw_sum += 0.5;
            }

            // Normalization curve:
            // Strong unambiguous purpose filename/folder match (sum ~5.4+) -> >= 0.72 (High).
            // Moderate match (sum ~3.5) -> ~0.62 (Medium).
            let score = (raw_sum / (raw_sum + 2.1)).clamp(0.0, 1.0);
            keyword_matches.sort_by(|a, b| {
                b.contribution
                    .total_cmp(&a.contribution)
                    .then_with(|| a.term.cmp(&b.term))
            });

            // Normalize individual match contributions so they are intuitive (0..=score).
            let total_raw: f64 = keyword_matches.iter().map(|m| m.contribution).sum();
            if total_raw > 0.0 {
                for m in &mut keyword_matches {
                    m.contribution = (m.contribution / total_raw) * score;
                }
            }

            let candidate = TaxonomyCandidate {
                topic_key: topic.topic_key.clone(),
                display_name: topic.display_name.clone(),
                score,
                matches: keyword_matches.into_iter().take(6).collect(),
                distinct_matches: distinct_terms,
            };

            let replace = match &best {
                None => true,
                Some(prev) => {
                    candidate.score > prev.score + 1e-9
                        || ((candidate.score - prev.score).abs() <= 1e-9
                            && candidate.topic_key < prev.topic_key)
                }
            };
            if replace {
                best = Some(candidate);
            }
        }

        best.or(fallback_best)
    }
}

/// Looks up a keyword using exact match first, then safe English plural/singular
/// normalization, then Korean compound-word substring matching.
fn lookup_term_tf(tokens: &BTreeMap<String, f64>, term: &str, field_name: &str) -> f64 {
    if let Some(&tf) = tokens.get(term)
        && tf > 0.0
    {
        return tf;
    }

    if term.is_ascii() {
        // Safe plural/singular match for English words >= 4 chars (avoids short acronyms).
        if term.len() >= 4 {
            let mut best = 0.0f64;
            let plural_s = format!("{term}s");
            if let Some(&tf) = tokens.get(&plural_s) {
                best = best.max(tf * 0.92);
            }
            if let Some(stem) = term.strip_suffix('s')
                && stem.len() >= 4
                && let Some(&tf) = tokens.get(stem)
            {
                best = best.max(tf * 0.92);
            }
            if let Some(stem) = term.strip_suffix("es")
                && stem.len() >= 4
                && let Some(&tf) = tokens.get(stem)
            {
                best = best.max(tf * 0.92);
            }
            if best > 0.0 {
                return best;
            }
        }
        return 0.0;
    }

    // Korean compound noun substring match (e.g. `카카오자기소개서` contains `자기소개서`).
    let term_chars = term.chars().count();
    let min_chars = if field_name == "content" { 3 } else { 2 };
    if term_chars >= min_chars {
        let mut sum = 0.0;
        for (tok, &tf) in tokens {
            let tok_chars = tok.chars().count();
            if tok_chars > term_chars && tok.contains(term) && is_hangul_str(tok) {
                sum += tf * 0.88;
            }
        }
        if sum > 0.0 {
            return sum;
        }
    }
    0.0
}

fn is_hangul_str(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| ('\u{AC00}'..='\u{D7A3}').contains(&c))
}

fn match_unambiguous_fallback(
    topic: &TaxonomyTopic,
    raw_filename_lower: Option<&str>,
    extension: Option<&str>,
) -> Option<TaxonomyCandidate> {
    if let Some(name) = raw_filename_lower {
        let compact = name.replace(' ', "");
        for prefix in &topic.filename_prefixes {
            let p = prefix.to_lowercase();
            let p_compact = p.replace(' ', "");
            if name.starts_with(&p) || compact.starts_with(&p_compact) {
                return Some(TaxonomyCandidate {
                    topic_key: topic.topic_key.clone(),
                    display_name: topic.display_name.clone(),
                    score: 0.68,
                    matches: vec![KeywordMatch {
                        term: p,
                        field: "filename".to_string(),
                        contribution: 0.68,
                    }],
                    distinct_matches: 1,
                });
            }
        }
    }
    if let Some(ext) = extension
        && topic
            .always_extensions
            .iter()
            .any(|h| h.eq_ignore_ascii_case(ext))
    {
        return Some(TaxonomyCandidate {
            topic_key: topic.topic_key.clone(),
            display_name: topic.display_name.clone(),
            score: 0.62,
            matches: vec![KeywordMatch {
                term: format!(".{}", ext.to_lowercase()),
                field: "extension".to_string(),
                contribution: 0.62,
            }],
            distinct_matches: 1,
        });
    }
    None
}
