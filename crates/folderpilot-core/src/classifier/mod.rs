//! Local-first hybrid topic classification engine.

pub mod ai_provider;
pub mod confidence;
pub mod prefix;
pub mod rules_md;
pub mod similarity;
pub mod taxonomy;
pub mod tfidf;
pub mod tokenizer;
pub mod topic_model;

pub use ai_provider::{
    AiClassificationContext, AiClassificationHint, AiClassifierProvider, NullAiProvider,
};
pub use confidence::calibrate_tier;
pub use prefix::{PrefixFamily, count_prefix_families, detect_prefix_family};
pub use rules_md::{
    CustomFormatRule, CustomPrefixRule, CustomRules, CustomTopicRule, DEFAULT_RULES_TEMPLATE_KO,
    FastPathMatch, FastPathRule, apply_custom_topics, interpolate_target_template,
    load_rules_markdown_file, match_custom_format, match_custom_prefix, match_fast_path_rule,
    parse_rules_markdown,
};
pub use similarity::{ClusterCandidate, TopicCluster, cluster_unmatched};
pub use taxonomy::{SeedTaxonomy, TaxonomyCandidate, TaxonomyKeyword, TaxonomyTopic};
pub use tfidf::{SparseVector, build_tfidf_vectors, cosine_similarity};
pub use tokenizer::{is_generic_dir_name, normalized_stem_key, tokenize_weighted};
pub use topic_model::{
    DiscoveredTopic, TopicDocument, TopicModelConfig, discover_topics_lda_ntm,
};

use crate::{
    cancel::CancelToken,
    config::ClassificationThresholds,
    events::{JobPhase, ProgressEvent, ProgressSink},
    extractor::ExtractionStatus,
    models::{
        ClassificationEvidence, ClassificationInput, ClassificationResult, ClassifierSource,
        ConfidenceTier, EntryType, KeywordMatch, MoveUnitRole,
    },
    utc_now_rfc3339,
};
use std::collections::BTreeMap;
use uuid::Uuid;

/// Configuration parameters tuning the local classification engine.
#[derive(Debug, Clone, Copy)]
pub struct ClassificationConfig {
    /// Cutoffs for `High` / `Medium` confidence tiers.
    pub thresholds: ClassificationThresholds,
    /// Minimum cosine similarity for clustering unmatched items.
    pub similarity_threshold: f64,
    /// Use Korean display names from taxonomy when available.
    pub prefer_korean_labels: bool,
    /// Enable internalized pure-Rust LDA + NTM ensemble topic modeling (default: `true`).
    pub use_topic_modeling: bool,
}

impl Default for ClassificationConfig {
    fn default() -> Self {
        Self {
            thresholds: ClassificationThresholds::default(),
            similarity_threshold: 0.38,
            prefer_korean_labels: false,
            use_topic_modeling: true,
        }
    }
}

/// Collects up to 30 child file and subfolder names (max depth 2) to summarize an
/// [`MoveUnitRole::AtomicFolder`] without expensive deep parsing.
#[must_use]
pub fn summarize_atomic_folder(dir: &std::path::Path) -> String {
    let mut names = Vec::new();
    collect_child_names(dir, 0, 2, 30, &mut names);
    names.join(" ")
}

fn collect_child_names(
    dir: &std::path::Path,
    depth: usize,
    max_depth: usize,
    max_items: usize,
    out: &mut Vec<String>,
) {
    if depth >= max_depth || out.len() >= max_items {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut sorted: Vec<_> = entries.flatten().collect();
    sorted.sort_by_key(|e| e.file_name());
    for entry in sorted {
        if out.len() >= max_items {
            break;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let stem = match name.rsplit_once('.') {
            Some((s, _)) if !s.is_empty() => s.to_string(),
            _ => name.clone(),
        };
        out.push(stem);
        if depth + 1 < max_depth
            && let Ok(ft) = entry.file_type()
            && ft.is_dir()
            && !ft.is_symlink()
        {
            collect_child_names(&entry.path(), depth + 1, max_depth, max_items, out);
        }
    }
}

/// Runs deterministic local-first classification over eligible move units.
///
/// Only `MoveTarget` files and `AtomicFolder` project directories are classified.
/// Never invokes network calls unless a caller explicitly injects a consented AI provider.
#[must_use]
pub fn classify_items(
    job_id: &str,
    session_id: &str,
    inputs: &[ClassificationInput],
    config: &ClassificationConfig,
    taxonomy: &SeedTaxonomy,
    cancel: &CancelToken,
    progress: &dyn ProgressSink,
) -> Vec<ClassificationResult> {
    classify_items_with_rules(
        job_id, session_id, inputs, config, taxonomy, None, cancel, progress,
    )
}

/// Runs deterministic local-first classification with optional user-defined Markdown rules.
#[allow(clippy::too_many_arguments)]
#[must_use]
pub fn classify_items_with_rules(
    job_id: &str,
    session_id: &str,
    inputs: &[ClassificationInput],
    config: &ClassificationConfig,
    taxonomy: &SeedTaxonomy,
    custom_rules: Option<&CustomRules>,
    cancel: &CancelToken,
    progress: &dyn ProgressSink,
) -> Vec<ClassificationResult> {
    let direct_taxonomy_mode = custom_rules.is_some_and(|r| r.direct_taxonomy_mode);
    let mut effective_taxonomy;
    let taxonomy_ref: &SeedTaxonomy = if let Some(rules) = custom_rules
        && !rules.topic_rules.is_empty()
    {
        if direct_taxonomy_mode {
            // In PARA-JD direct taxonomy mode, compete strictly against the user's defined taxonomy.
            effective_taxonomy = SeedTaxonomy { topics: Vec::new() };
        } else {
            effective_taxonomy = taxonomy.clone();
        }
        apply_custom_topics(&mut effective_taxonomy, &rules.topic_rules);
        &effective_taxonomy
    } else {
        taxonomy
    };
    let effective_config = if let Some(rules) = custom_rules
        && let Some(high) = rules.confidence_threshold
    {
        let mut c = *config;
        c.thresholds.high = high;
        c.thresholds.medium = c.thresholds.medium.min((high - 0.1).max(0.1));
        c
    } else {
        *config
    };
    let fast_path_rules: &[FastPathRule] = custom_rules
        .map(|r| r.fast_path_rules.as_slice())
        .unwrap_or(&[]);
    let needs_exif_scan = fast_path_rules.iter().any(|r| r.has_exif_date);
    let custom_prefixes: &[CustomPrefixRule] = custom_rules
        .map(|r| r.prefix_rules.as_slice())
        .unwrap_or(&[]);
    let mut eligible: Vec<&ClassificationInput> = inputs
        .iter()
        .filter(|inp| {
            matches!(
                inp.item.move_unit_role,
                MoveUnitRole::MoveTarget | MoveUnitRole::AtomicFolder
            )
        })
        .collect();

    // Deterministic ordering by relative path regardless of OS traversal order.
    eligible.sort_by(|a, b| a.item.relative_path.cmp(&b.item.relative_path));

    let n = eligible.len();
    if n == 0 {
        return Vec::new();
    }

    let now = utc_now_rfc3339();
    let mut combined_docs: Vec<BTreeMap<String, f64>> = Vec::with_capacity(n);
    let mut stem_keys: Vec<String> = Vec::with_capacity(n);
    let mut parent_rels: Vec<String> = Vec::with_capacity(n);
    let mut tax_matches: Vec<Option<TaxonomyCandidate>> = Vec::with_capacity(n);

    // Stage 0: Detect leading format-prefix families (user custom rules first, then built-in standards).
    let detected_prefixes: Vec<Option<PrefixFamily>> = eligible
        .iter()
        .map(|inp| {
            if inp.item.entry_type == EntryType::File {
                match_custom_prefix(&inp.item.name, custom_prefixes)
                    .or_else(|| detect_prefix_family(&inp.item.name))
            } else {
                None
            }
        })
        .collect();
    let global_prefix_counts = {
        let mut counts = std::collections::BTreeMap::new();
        for fam in detected_prefixes.iter().flatten() {
            *counts.entry(fam.topic_key.clone()).or_insert(0usize) += 1;
        }
        counts
    };
    let active_prefix_for = |idx: usize| -> Option<&PrefixFamily> {
        let fam = detected_prefixes[idx].as_ref()?;
        if fam.is_known_standard
            || global_prefix_counts
                .get(&fam.topic_key)
                .copied()
                .unwrap_or(0)
                >= 2
        {
            Some(fam)
        } else {
            None
        }
    };

    // Stage 1: Tokenize weighted fields + Seed Taxonomy matching.
    for (idx, inp) in eligible.iter().enumerate() {
        if cancel.is_cancelled() {
            return Vec::new();
        }

        let filename_stem = file_stem_for_tokens(&inp.item.name, inp.item.entry_type);
        let filename_tokens = tokenize_weighted(filename_stem);
        let title_tokens = inp
            .title
            .as_deref()
            .map(tokenize_weighted)
            .unwrap_or_default();

        let parent_rel = inp
            .item
            .relative_path
            .rsplit_once('/')
            .map(|(p, _)| p.to_string())
            .unwrap_or_default();
        // Walk all non-generic ancestor directory names (not only immediate parent),
        // so `이력서/삼성/홍길동.pdf` retains `이력서` topic context.
        let mut parent_tokens: BTreeMap<String, f64> = BTreeMap::new();
        for seg in parent_rel.split('/') {
            if !seg.is_empty() && !is_generic_dir_name(seg) {
                let seg_tokens = tokenize_weighted(seg);
                merge_weighted(&mut parent_tokens, &seg_tokens, 1.0);
            }
        }

        let content_tokens = inp
            .content_text
            .as_deref()
            .map(tokenize_weighted)
            .unwrap_or_default();

        let mut merged: BTreeMap<String, f64> = BTreeMap::new();
        merge_weighted(&mut merged, &filename_tokens, 3.0);
        merge_weighted(&mut merged, &title_tokens, 2.5);
        merge_weighted(&mut merged, &parent_tokens, 1.5);
        merge_weighted(&mut merged, &content_tokens, 1.0);

        let fields: [(&'static str, f64, &BTreeMap<String, f64>); 4] = [
            ("filename", 3.0, &filename_tokens),
            ("title", 2.5, &title_tokens),
            ("parent_dir", 1.5, &parent_tokens),
            ("content", 1.0, &content_tokens),
        ];

        let raw_name_lower = inp.item.name.to_lowercase();
        let mut best_tax = taxonomy_ref.match_best_with_name(
            &fields,
            Some(&raw_name_lower),
            inp.item.extension.as_deref(),
        );
        if let Some(ref mut cand) = best_tax
            && config.prefer_korean_labels
            && let Some(t) = taxonomy_ref
                .topics
                .iter()
                .find(|t| t.topic_key == cand.topic_key)
        {
            cand.display_name = t.display_name_ko.clone();
        }

        combined_docs.push(merged);
        stem_keys.push(normalized_stem_key(&inp.item.name));
        parent_rels.push(parent_rel);
        tax_matches.push(best_tax);

        if idx == 0 || (idx + 1) == n || (idx + 1).is_multiple_of(25) {
            let pct = ((idx + 1) as f32 / n as f32) * 50.0;
            progress.on_progress(ProgressEvent {
                job_id: job_id.to_string(),
                phase: JobPhase::Classifying,
                current: (idx + 1) as u64,
                total: n as u64,
                percent: pct,
                message: format!("Analyzing taxonomy {}/{n}", idx + 1),
                current_item: Some(inp.item.relative_path.clone()),
            });
        }
    }

    // Stage 2: TF-IDF vectors + Unsupervised clustering for items without High taxonomy match.
    let tfidf_vectors = build_tfidf_vectors(&combined_docs);
    let mut unmatched_candidates: Vec<ClusterCandidate<'_>> = Vec::new();
    for (idx, tax) in tax_matches.iter().enumerate() {
        let is_high_tax = tax
            .as_ref()
            .is_some_and(|c| c.score >= config.thresholds.high);
        if !is_high_tax {
            unmatched_candidates.push(ClusterCandidate {
                global_idx: idx,
                stem_key: &stem_keys[idx],
                parent_rel: &parent_rels[idx],
                vector: &tfidf_vectors[idx],
                relative_path: &eligible[idx].item.relative_path,
            });
        }
    }

    let clusters = cluster_unmatched(&unmatched_candidates, config.similarity_threshold);
    let mut cluster_for_idx: BTreeMap<usize, &TopicCluster> = BTreeMap::new();
    for cluster in &clusters {
        for &global_idx in &cluster.member_indices {
            cluster_for_idx.entry(global_idx).or_insert(cluster);
        }
    }

    // Stage 2b: Internalized LDA + NTM ensemble topic modeling (enabled by default)
    // over remaining unmatched items not already assigned to a High taxonomy match or tight cluster.
    let topic_model_results: Vec<DiscoveredTopic> = if config.use_topic_modeling {
        let tm_docs: Vec<TopicDocument<'_>> = unmatched_candidates
            .iter()
            .filter(|c| !cluster_for_idx.contains_key(&c.global_idx))
            .map(|c| TopicDocument {
                global_idx: c.global_idx,
                weighted_terms: &combined_docs[c.global_idx],
            })
            .collect();
        discover_topics_lda_ntm(&tm_docs, &TopicModelConfig::default())
    } else {
        Vec::new()
    };
    let mut topic_model_for_idx: BTreeMap<usize, &DiscoveredTopic> = BTreeMap::new();
    for tm in &topic_model_results {
        for &global_idx in &tm.member_indices {
            topic_model_for_idx.entry(global_idx).or_insert(tm);
        }
    }

    // Stage 3: Select single winning topic per item with deterministic tie-breaking.
    // Order: Stage 2 Fast-Path rules -> Prefix families -> Taxonomy / TF-IDF clustering.
    let mut results = Vec::with_capacity(n);
    for (idx, inp) in eligible.iter().enumerate() {
        let is_atomic = inp.item.move_unit_role == MoveUnitRole::AtomicFolder;

        if inp.item.entry_type == EntryType::File && !fast_path_rules.is_empty() {
            let exif_date = if needs_exif_scan
                && crate::extractor::is_exif_media_extension(inp.item.extension.as_deref())
            {
                crate::extractor::extract_exif_date(
                    std::path::Path::new(&inp.item.absolute_path),
                    inp.item.extension.as_deref(),
                )
            } else {
                None
            };
            if let Some(fp) = match_fast_path_rule(
                &inp.item.name,
                inp.item.extension.as_deref(),
                inp.item.modified_at.as_deref(),
                exif_date.as_ref(),
                fast_path_rules,
            ) {
                let reason = if let Some(ref ren) = fp.suggested_filename {
                    format!(
                        "Matched fast-path rule '{}' -> '{}/{ren}'",
                        fp.rule_id, fp.target_dir
                    )
                } else {
                    format!(
                        "Matched fast-path rule '{}' -> '{}'",
                        fp.rule_id, fp.target_dir
                    )
                };
                results.push(ClassificationResult {
                    id: format!("cl_{}", Uuid::now_v7()),
                    session_id: session_id.to_string(),
                    file_meta_id: inp.item.id.clone(),
                    topic_key: Some(format!("direct::{}", fp.target_dir)),
                    topic_label: Some(fp.target_dir.clone()),
                    confidence_score: 0.95,
                    confidence_tier: ConfidenceTier::High,
                    classifier_source: ClassifierSource::Taxonomy,
                    evidence: ClassificationEvidence {
                        source: ClassifierSource::Taxonomy,
                        matched_keywords: vec![KeywordMatch {
                            term: fp.rule_id,
                            field: if exif_date.is_some() {
                                "exif".to_string()
                            } else {
                                "fast_path".to_string()
                            },
                            contribution: 0.95,
                        }],
                        similar_items: Vec::new(),
                        extraction_status: inp.extraction_status.as_db_str().to_string(),
                        decision_reason: reason,
                        suggested_filename: fp.suggested_filename,
                    },
                    classified_at: now.clone(),
                });
                continue;
            }
        }

        if !direct_taxonomy_mode && let Some(fam) = active_prefix_for(idx) {
            results.push(ClassificationResult {
                id: format!("cl_{}", Uuid::now_v7()),
                session_id: session_id.to_string(),
                file_meta_id: inp.item.id.clone(),
                topic_key: Some(fam.topic_key.clone()),
                topic_label: Some(fam.label.clone()),
                confidence_score: 0.90,
                confidence_tier: ConfidenceTier::High,
                classifier_source: ClassifierSource::Taxonomy,
                evidence: ClassificationEvidence {
                    source: ClassifierSource::Taxonomy,
                    matched_keywords: vec![KeywordMatch {
                        term: fam.matched_token.to_lowercase(),
                        field: "filename".to_string(),
                        contribution: 0.90,
                    }],
                    similar_items: Vec::new(),
                    extraction_status: inp.extraction_status.as_db_str().to_string(),
                    decision_reason: format!(
                        "Grouped by leading format prefix '{}' ({})",
                        fam.matched_token, fam.label
                    ),
                    suggested_filename: None,
                },
                classified_at: now.clone(),
            });
            continue;
        }

        let tax_opt = &tax_matches[idx];
        let cluster_opt = cluster_for_idx.get(&idx).copied();

        let (topic_key, topic_label, score, source, matched_keywords, similar_items, reason) =
            match (tax_opt, cluster_opt) {
                (Some(t), Some(c)) => {
                    let cluster_score = if c.same_stem_pair {
                        0.76
                    } else {
                        (c.cohesion * 0.85).clamp(0.0, 0.82)
                    };
                    if t.score >= cluster_score {
                        let peers = sibling_paths(&eligible, idx, &c.member_indices);
                        (
                            Some(t.topic_key.clone()),
                            Some(t.display_name.clone()),
                            t.score,
                            ClassifierSource::LocalHybrid,
                            t.matches.clone(),
                            peers,
                            format!(
                                "Matched {} taxonomy keyword(s) with supporting cluster peers",
                                t.distinct_matches
                            ),
                        )
                    } else {
                        let peers = sibling_paths(&eligible, idx, &c.member_indices);
                        let kw = c
                            .top_terms
                            .iter()
                            .take(4)
                            .map(|term| KeywordMatch {
                                term: term.clone(),
                                field: if c.same_stem_pair {
                                    "filename".to_string()
                                } else {
                                    "content".to_string()
                                },
                                contribution: cluster_score / c.top_terms.len().max(1) as f64,
                            })
                            .collect();
                        (
                            Some(c.topic_key.clone()),
                            Some(c.label.clone()),
                            cluster_score,
                            ClassifierSource::Cluster,
                            kw,
                            peers,
                            if c.same_stem_pair {
                                "Grouped by identical normalized filename stem".to_string()
                            } else {
                                format!(
                                    "Clustered by TF-IDF cosine similarity (cohesion {:.2})",
                                    c.cohesion
                                )
                            },
                        )
                    }
                }
                (Some(t), None) => (
                    Some(t.topic_key.clone()),
                    Some(t.display_name.clone()),
                    t.score,
                    ClassifierSource::Taxonomy,
                    t.matches.clone(),
                    Vec::new(),
                    format!(
                        "Matched {} distinct taxonomy keyword(s)",
                        t.distinct_matches
                    ),
                ),
                (None, Some(c)) => {
                    let cluster_score = if c.same_stem_pair {
                        0.76
                    } else {
                        (c.cohesion * 0.85).clamp(0.0, 0.82)
                    };
                    let peers = sibling_paths(&eligible, idx, &c.member_indices);
                    let kw = c
                        .top_terms
                        .iter()
                        .take(4)
                        .map(|term| KeywordMatch {
                            term: term.clone(),
                            field: if c.same_stem_pair {
                                "filename".to_string()
                            } else {
                                "content".to_string()
                            },
                            contribution: cluster_score / c.top_terms.len().max(1) as f64,
                        })
                        .collect();
                    (
                        Some(c.topic_key.clone()),
                        Some(c.label.clone()),
                        cluster_score,
                        ClassifierSource::Cluster,
                        kw,
                        peers,
                        if c.same_stem_pair {
                            "Grouped by identical normalized filename stem".to_string()
                        } else {
                            format!(
                                "Clustered by TF-IDF cosine similarity (cohesion {:.2})",
                                c.cohesion
                            )
                        },
                    )
                }
                (None, None) => {
                    if let Some(tm) = topic_model_for_idx.get(&idx).copied() {
                        // In direct taxonomy mode, try aligning the discovered LDA+NTM topic
                        // to a declared decimal taxonomy folder; otherwise keep the topic label
                        // so the planner applies the rule's `unnumbered_fallback_folder` safely.
                        let aligned_tax = if direct_taxonomy_mode {
                            taxonomy_ref
                                .topics
                                .iter()
                                .filter_map(|t| {
                                    let overlap = tm
                                        .top_terms
                                        .iter()
                                        .filter(|term| {
                                            t.keywords
                                                .iter()
                                                .any(|kw| kw.term.eq_ignore_ascii_case(term))
                                        })
                                        .count();
                                    if overlap > 0 {
                                        Some((overlap, t))
                                    } else {
                                        None
                                    }
                                })
                                .max_by_key(|(overlap, t)| (*overlap, &t.topic_key))
                                .map(|(_, t)| t)
                        } else {
                            None
                        };
                        let (tm_key, tm_label) = if let Some(t) = aligned_tax {
                            let label = if config.prefer_korean_labels {
                                t.display_name_ko.clone()
                            } else {
                                t.display_name.clone()
                            };
                            (t.topic_key.clone(), label)
                        } else {
                            (tm.topic_key.clone(), tm.label.clone())
                        };
                        let tm_score = (tm.confidence * 0.82).clamp(0.45, 0.78);
                        let kw = tm
                            .top_terms
                            .iter()
                            .take(4)
                            .map(|term| KeywordMatch {
                                term: term.clone(),
                                field: "lda_ntm".to_string(),
                                contribution: tm_score / tm.top_terms.len().max(1) as f64,
                            })
                            .collect();
                        (
                            Some(tm_key),
                            Some(tm_label),
                            tm_score,
                            ClassifierSource::LocalHybrid,
                            kw,
                            Vec::new(),
                            format!(
                                "Topic modeled by LDA+NTM ensemble (lda={:.2}, ntm={:.2}, terms=[{}])",
                                tm.lda_score,
                                tm.ntm_score,
                                tm.top_terms.join(", ")
                            ),
                        )
                    } else {
                        (
                            None,
                            None,
                            0.0,
                            ClassifierSource::LocalHybrid,
                            Vec::new(),
                            Vec::new(),
                            match inp.extraction_status {
                                ExtractionStatus::Ok => {
                                    "Insufficient topic keywords or similarity peers".to_string()
                                }
                                other => format!(
                                    "No strong filename match (extraction: {})",
                                    other.as_db_str()
                                ),
                            },
                        )
                    }
                }
            };

        let tier = calibrate_tier(
            score,
            effective_config.thresholds,
            inp.extraction_status,
            is_atomic,
        );
        let (mut final_key, mut final_label) = if tier == ConfidenceTier::Unclassified {
            (None, None)
        } else {
            (topic_key, topic_label)
        };
        let mut final_reason = reason;

        // Resolve template placeholders (e.g. `{mtime.year}` normalized from `연도별`)
        // in content-based direct taxonomy classification results.
        if direct_taxonomy_mode
            && let Some(ref raw_label) = final_label
            && raw_label.contains('{')
            && raw_label.contains('}')
        {
            let exif_date = if raw_label.contains("{exif.")
                && inp.item.entry_type == EntryType::File
                && crate::extractor::is_exif_media_extension(inp.item.extension.as_deref())
            {
                crate::extractor::extract_exif_date(
                    std::path::Path::new(&inp.item.absolute_path),
                    inp.item.extension.as_deref(),
                )
            } else {
                None
            };
            let resolved = interpolate_target_template(
                raw_label,
                inp.item.modified_at.as_deref(),
                exif_date.as_ref(),
            );
            if !resolved.is_empty() {
                if final_key
                    .as_deref()
                    .is_some_and(|k| k.starts_with("direct::"))
                {
                    final_key = Some(format!("direct::{resolved}"));
                }
                final_reason = format!("{final_reason} -> '{resolved}'");
                final_label = Some(resolved);
            }
        }

        results.push(ClassificationResult {
            id: format!("cl_{}", Uuid::now_v7()),
            session_id: session_id.to_string(),
            file_meta_id: inp.item.id.clone(),
            topic_key: final_key,
            topic_label: final_label,
            confidence_score: score,
            confidence_tier: tier,
            classifier_source: source,
            evidence: ClassificationEvidence {
                source,
                matched_keywords,
                similar_items,
                extraction_status: inp.extraction_status.as_db_str().to_string(),
                decision_reason: final_reason,
                suggested_filename: None,
            },
            classified_at: now.clone(),
        });
    }

    progress.on_progress(ProgressEvent {
        job_id: job_id.to_string(),
        phase: JobPhase::Classifying,
        current: n as u64,
        total: n as u64,
        percent: 100.0,
        message: format!("Classified {n} items"),
        current_item: None,
    });

    results
}

fn file_stem_for_tokens(name: &str, entry_type: EntryType) -> &str {
    if entry_type == EntryType::Dir {
        return name;
    }
    match name.rsplit_once('.') {
        Some((stem, _)) if !stem.is_empty() => stem,
        _ => name,
    }
}

fn merge_weighted(dest: &mut BTreeMap<String, f64>, src: &BTreeMap<String, f64>, weight: f64) {
    for (term, &val) in src {
        *dest.entry(term.clone()).or_insert(0.0) += val * weight;
    }
}

fn sibling_paths(
    eligible: &[&ClassificationInput],
    self_idx: usize,
    members: &[usize],
) -> Vec<String> {
    members
        .iter()
        .filter(|&&i| i != self_idx)
        .take(5)
        .map(|&i| eligible[i].item.relative_path.clone())
        .collect()
}
