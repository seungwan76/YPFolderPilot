//! Deterministic similarity clustering with Same-Stem pairing, Inverted Index
//! optimization for large corpora (`N > 2,000`), and centroid cohesion guards.

use crate::classifier::tfidf::{SparseVector, cosine_similarity};
use std::collections::{BTreeMap, BTreeSet};

const INVERTED_INDEX_THRESHOLD: usize = 2_000;
const SAME_STEM_SIMILARITY: f64 = 0.90;

/// Unsupervised topic cluster formed from related unclassified documents.
#[derive(Debug, Clone)]
pub struct TopicCluster {
    /// Deterministic topic key (`cluster_<slug>`).
    pub topic_key: String,
    /// Human-readable folder label derived from top TF-IDF terms.
    pub label: String,
    /// Indices into the input slice passed to [`cluster_unmatched`].
    pub member_indices: Vec<usize>,
    /// Average cohesion score across members relative to cluster centroid (`0.0..=1.0`).
    pub cohesion: f64,
    /// Top representative terms shared by cluster members.
    pub top_terms: Vec<String>,
    /// True when formed primarily via strong same-stem pairing.
    pub same_stem_pair: bool,
}

/// Metadata slice needed for clustering a subset of unmatched items.
pub struct ClusterCandidate<'a> {
    /// Original index inside the full classification batch.
    pub global_idx: usize,
    /// Normalized stem key for same-stem pairing.
    pub stem_key: &'a str,
    /// Parent relative directory (empty for root).
    pub parent_rel: &'a str,
    /// L2-normalized TF-IDF vector.
    pub vector: &'a SparseVector,
    /// Filename-only lowercase tokens for crisp naming.
    pub relative_path: &'a str,
}

/// Groups unmatched documents deterministically using same-stem edges and cosine similarity.
#[must_use]
pub fn cluster_unmatched(
    candidates: &[ClusterCandidate<'_>],
    similarity_threshold: f64,
) -> Vec<TopicCluster> {
    let n = candidates.len();
    if n < 2 {
        return Vec::new();
    }

    // Build adjacency list deterministically.
    let mut adj: Vec<BTreeMap<usize, f64>> = vec![BTreeMap::new(); n];
    let mut same_stem_edges: BTreeSet<(usize, usize)> = BTreeSet::new();

    // 1) Same-Stem strong pairing (e.g. `linux_driver.c` + `linux_driver.h`, `report.pdf` + `report_backup.pdf`).
    // Ignore short stems and generic words so unrelated files aren't forced together.
    let mut stem_groups: BTreeMap<(&str, &str), Vec<usize>> = BTreeMap::new();
    for (i, c) in candidates.iter().enumerate() {
        if c.stem_key.chars().count() >= 3 && !is_noise_stem(c.stem_key) {
            stem_groups
                .entry((c.parent_rel, c.stem_key))
                .or_default()
                .push(i);
        }
    }
    for indices in stem_groups.into_values() {
        if indices.len() >= 2 {
            for a in 0..indices.len() {
                for b in (a + 1)..indices.len() {
                    let (u, v) = (indices[a], indices[b]);
                    adj[u].insert(v, SAME_STEM_SIMILARITY);
                    adj[v].insert(u, SAME_STEM_SIMILARITY);
                    same_stem_edges.insert((u.min(v), u.max(v)));
                }
            }
        }
    }

    // 2) TF-IDF Cosine similarity (Inverted Index pruning when N > 2,000).
    let candidate_pairs: BTreeSet<(usize, usize)> = if n > INVERTED_INDEX_THRESHOLD {
        let mut inverted: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
        for (i, c) in candidates.iter().enumerate() {
            for term in c.vector.keys() {
                inverted.entry(term.as_str()).or_default().push(i);
            }
        }
        let mut shared_counts: BTreeMap<(usize, usize), usize> = BTreeMap::new();
        for postings in inverted.into_values() {
            if postings.len() > 250 {
                // Skip overly common terms during candidate generation.
                continue;
            }
            for a in 0..postings.len() {
                for b in (a + 1)..postings.len() {
                    let pair = (postings[a], postings[b]);
                    *shared_counts.entry(pair).or_insert(0) += 1;
                }
            }
        }
        shared_counts
            .into_iter()
            .filter_map(|(pair, cnt)| if cnt >= 2 { Some(pair) } else { None })
            .collect()
    } else {
        let mut all = BTreeSet::new();
        for i in 0..n {
            for j in (i + 1)..n {
                all.insert((i, j));
            }
        }
        all
    };

    for (i, j) in candidate_pairs {
        if adj[i].contains_key(&j) {
            continue;
        }
        let sim = cosine_similarity(candidates[i].vector, candidates[j].vector);
        if sim >= similarity_threshold {
            adj[i].insert(j, sim);
            adj[j].insert(i, sim);
        }
    }

    // 3) Connected components with centroid cohesion check to prevent chain drift.
    let mut visited = vec![false; n];
    let mut clusters = Vec::new();

    for start in 0..n {
        if visited[start] || adj[start].is_empty() {
            continue;
        }
        let mut stack = vec![start];
        let mut comp = Vec::new();
        visited[start] = true;

        while let Some(u) = stack.pop() {
            comp.push(u);
            for &v in adj[u].keys() {
                if !visited[v] {
                    visited[v] = true;
                    stack.push(v);
                }
            }
        }
        comp.sort_unstable();
        if comp.len() < 2 {
            continue;
        }

        // Compute centroid and drop weak outliers causing chain drift.
        let centroid = compute_centroid(candidates, &comp);
        let mut is_same_stem_only = true;
        for a in 0..comp.len() {
            for b in (a + 1)..comp.len() {
                let pair = (comp[a].min(comp[b]), comp[a].max(comp[b]));
                if !same_stem_edges.contains(&pair) {
                    is_same_stem_only = false;
                }
            }
        }

        let cohesive: Vec<usize> = if is_same_stem_only {
            comp
        } else {
            comp.into_iter()
                .filter(|&idx| {
                    let c_sim = cosine_similarity(candidates[idx].vector, &centroid);
                    c_sim >= similarity_threshold.max(0.28)
                        || adj[idx].values().any(|&w| w >= SAME_STEM_SIMILARITY)
                })
                .collect()
        };

        if cohesive.len() < 2 {
            continue;
        }

        let top_terms = derive_top_terms(candidates, &cohesive, is_same_stem_only);
        let label = if top_terms.is_empty() {
            "Grouped Items".to_string()
        } else {
            top_terms
                .iter()
                .take(2)
                .map(|t| title_case_term(t))
                .collect::<Vec<String>>()
                .join(" ")
        };

        let slug = sanitize_topic_key(&label);
        let avg_cohesion = if is_same_stem_only {
            SAME_STEM_SIMILARITY
        } else {
            let final_centroid = compute_centroid(candidates, &cohesive);
            let sum: f64 = cohesive
                .iter()
                .map(|&idx| cosine_similarity(candidates[idx].vector, &final_centroid))
                .sum();
            (sum / cohesive.len() as f64).clamp(0.0, 1.0)
        };

        let member_indices: Vec<usize> =
            cohesive.iter().map(|&i| candidates[i].global_idx).collect();
        clusters.push(TopicCluster {
            topic_key: format!("cluster_{slug}"),
            label,
            member_indices,
            cohesion: avg_cohesion,
            top_terms,
            same_stem_pair: is_same_stem_only,
        });
    }

    clusters.sort_by(|a, b| a.topic_key.cmp(&b.topic_key));
    clusters
}

fn compute_centroid(candidates: &[ClusterCandidate<'_>], indices: &[usize]) -> SparseVector {
    let mut sum: SparseVector = BTreeMap::new();
    for &i in indices {
        for (term, &w) in candidates[i].vector {
            *sum.entry(term.clone()).or_insert(0.0) += w;
        }
    }
    let norm: f64 = sum.values().map(|v| v * v).sum::<f64>().sqrt();
    if norm > 0.0 {
        for val in sum.values_mut() {
            *val /= norm;
        }
    }
    sum
}

fn derive_top_terms(
    candidates: &[ClusterCandidate<'_>],
    indices: &[usize],
    same_stem_only: bool,
) -> Vec<String> {
    if same_stem_only && let Some(&first) = indices.first() {
        let stem = candidates[first].stem_key;
        let parts: Vec<String> = stem
            .split(['_', '-', ' '])
            .filter(|s| s.len() >= 2)
            .take(2)
            .map(str::to_lowercase)
            .collect();
        if !parts.is_empty() {
            return parts;
        }
    }

    let mut term_scores: BTreeMap<String, f64> = BTreeMap::new();
    for &i in indices {
        for (term, &w) in candidates[i].vector {
            *term_scores.entry(term.clone()).or_insert(0.0) += w;
        }
    }

    let mut ranked: Vec<(String, f64)> = term_scores
        .into_iter()
        .filter(|(t, _)| !is_weak_label_term(t))
        .collect();
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    ranked.into_iter().take(4).map(|(t, _)| t).collect()
}

fn is_weak_label_term(term: &str) -> bool {
    if term.chars().count() < 2 {
        return true;
    }
    if term.chars().all(|c| c.is_ascii_digit()) {
        return true;
    }
    matches!(
        term,
        "img"
            | "dsc"
            | "pxl"
            | "scan"
            | "file"
            | "copy"
            | "temp"
            | "tmp"
            | "pdf"
            | "docx"
            | "xlsx"
            | "pptx"
            | "txt"
            | "png"
            | "jpg"
            | "jpeg"
            | "zip"
            | "sample"
            | "example"
            | "template"
    )
}

fn title_case_term(term: &str) -> String {
    if term.is_ascii() {
        let mut chars = term.chars();
        match chars.next() {
            Some(first) => first.to_ascii_uppercase().to_string() + chars.as_str(),
            None => String::new(),
        }
    } else {
        term.to_string()
    }
}

fn sanitize_topic_key(label: &str) -> String {
    let mut out = String::new();
    for ch in label.chars() {
        if ch.is_alphanumeric() {
            for low in ch.to_lowercase() {
                out.push(low);
            }
        } else if !out.ends_with('_') && !out.is_empty() {
            out.push('_');
        }
    }
    let trimmed = out.trim_matches('_').to_string();
    if trimmed.is_empty() {
        "group".to_string()
    } else {
        trimmed
    }
}

fn is_noise_stem(stem: &str) -> bool {
    matches!(
        stem,
        "unknown"
            | "untitled"
            | "document"
            | "file"
            | "new"
            | "test"
            | "temp"
            | "misc"
            | "문서"
            | "파일"
    )
}
