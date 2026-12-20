//! Deterministic TF-IDF vector construction with L2 normalization.

use std::collections::BTreeMap;

/// Sparse L2-normalized TF-IDF vector using deterministic `BTreeMap` key ordering.
pub type SparseVector = BTreeMap<String, f64>;

/// Computes smoothed IDF weights and L2-normalized TF-IDF vectors for a corpus.
#[must_use]
pub fn build_tfidf_vectors(weighted_docs: &[BTreeMap<String, f64>]) -> Vec<SparseVector> {
    let n = weighted_docs.len() as f64;
    if weighted_docs.is_empty() {
        return Vec::new();
    }

    let mut df: BTreeMap<String, usize> = BTreeMap::new();
    for doc in weighted_docs {
        for term in doc.keys() {
            *df.entry(term.clone()).or_insert(0) += 1;
        }
    }

    weighted_docs
        .iter()
        .map(|doc| {
            let mut vec: SparseVector = BTreeMap::new();
            let mut norm_sq = 0.0;

            for (term, &raw_tf) in doc {
                if raw_tf <= 0.0 {
                    continue;
                }
                let tf = 1.0 + raw_tf.max(1.0).ln();
                let doc_freq = df.get(term).copied().unwrap_or(1) as f64;
                let idf = ((1.0 + n) / (1.0 + doc_freq)).ln() + 1.0;
                let w = tf * idf;
                norm_sq += w * w;
                vec.insert(term.clone(), w);
            }

            let norm = norm_sq.sqrt();
            if norm > 0.0 {
                for val in vec.values_mut() {
                    *val /= norm;
                }
            }
            vec
        })
        .collect()
}

/// Cosine similarity between two L2-normalized sparse vectors.
#[must_use]
pub fn cosine_similarity(a: &SparseVector, b: &SparseVector) -> f64 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let (small, large) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    let mut dot = 0.0;
    for (term, &w_a) in small {
        if let Some(&w_b) = large.get(term) {
            dot += w_a * w_b;
        }
    }
    dot.clamp(0.0, 1.0)
}
