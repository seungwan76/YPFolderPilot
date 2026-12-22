//! Pure-Rust, deterministic, offline-first topic modeling combining:
//! 1. **LDA (Latent Dirichlet Allocation)** via Collapsed Gibbs Sampling
//!    (Griffiths & Steyvers, 2004).
//! 2. **NTM (Neural Topic Model)** via a lightweight ProdLDA-style Bag-of-Words
//!    softmax autoencoder trained with analytical gradients.
//!
//! Zero external ML or RNG crates are required. All randomness uses a fixed-seed
//! `SplitMix64` generator so results are 100% reproducible across runs.

use std::collections::BTreeMap;

const DEFAULT_SEED: u64 = 0xF01D_E917_0DA0_2026;
const MAX_VOCAB_SIZE: usize = 512;
const MAX_TOPICS: usize = 12;
const MIN_TOPICS: usize = 2;
const MAX_TERM_COUNT_PER_DOC: usize = 20;

/// Configuration for the internalized LDA + NTM ensemble topic model.
#[derive(Debug, Clone, Copy)]
pub struct TopicModelConfig {
    /// Number of collapsed Gibbs sampling sweeps for LDA.
    pub lda_iterations: usize,
    /// Number of gradient-descent epochs for NTM.
    pub ntm_epochs: usize,
    /// Hidden layer width for the NTM encoder.
    pub ntm_hidden_dim: usize,
    /// Learning rate for NTM parameter updates.
    pub ntm_learning_rate: f64,
    /// Blending weight for LDA vs NTM (`0.0` = pure NTM, `1.0` = pure LDA).
    pub lda_weight: f64,
    /// Minimum fused topic probability required to assign a document to a latent topic.
    pub min_assignment_prob: f64,
    /// Minimum document count required to emit a discovered latent topic.
    pub min_topic_docs: usize,
}

impl Default for TopicModelConfig {
    fn default() -> Self {
        Self {
            lda_iterations: 35,
            ntm_epochs: 25,
            ntm_hidden_dim: 16,
            ntm_learning_rate: 0.12,
            lda_weight: 0.5,
            min_assignment_prob: 0.45,
            min_topic_docs: 2,
        }
    }
}

/// Discovered latent topic returned by the LDA + NTM ensemble.
#[derive(Debug, Clone)]
pub struct DiscoveredTopic {
    /// Stable deterministic topic key (`topic_model_<slug>`).
    pub topic_key: String,
    /// Human-readable folder label derived from top topic-word terms.
    pub label: String,
    /// Original `global_idx` values of documents assigned to this topic.
    pub member_indices: Vec<usize>,
    /// Mean fused posterior probability across assigned documents (`0.0..=1.0`).
    pub confidence: f64,
    /// Highest-probability representative terms for the topic.
    pub top_terms: Vec<String>,
    /// Average LDA posterior probability for members.
    pub lda_score: f64,
    /// Average NTM softmax probability for members.
    pub ntm_score: f64,
}

/// Input document representation for topic modeling.
pub struct TopicDocument<'a> {
    /// Original index inside the full classification batch.
    pub global_idx: usize,
    /// Weighted term frequencies produced by the tokenizer.
    pub weighted_terms: &'a BTreeMap<String, f64>,
}

/// Deterministic `SplitMix64` PRNG for reproducible Gibbs sampling and weight init.
struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn next_f64(&mut self) -> f64 {
        // Uniform in [0, 1).
        ((self.next_u64() >> 11) as f64) * (1.0 / ((1u64 << 53) as f64))
    }
}

/// Result of fitting a single topic model (LDA or NTM).
struct FittedModel {
    /// Document-topic distributions `[doc][topic]`.
    theta: Vec<Vec<f64>>,
    /// Topic-word distributions `[topic][vocab]`.
    phi: Vec<Vec<f64>>,
}

/// Discovers latent topics across unclustered documents using an ensemble of
/// **LDA (Collapsed Gibbs Sampling)** and **NTM (ProdLDA-style Neural Autoencoder)**.
#[must_use]
pub fn discover_topics_lda_ntm(
    docs: &[TopicDocument<'_>],
    config: &TopicModelConfig,
) -> Vec<DiscoveredTopic> {
    let n_docs = docs.len();
    if n_docs < config.min_topic_docs.max(2) {
        return Vec::new();
    }

    // Build deterministic vocabulary filtered for informative multi-doc or high-weight terms.
    let (vocab, doc_term_counts) = build_corpus_matrix(docs);
    let vocab_size = vocab.len();
    if vocab_size < 2 {
        return Vec::new();
    }

    // Drop documents with zero retained terms from fitting (kept unassigned safely).
    let active_positions: Vec<usize> = doc_term_counts
        .iter()
        .enumerate()
        .filter_map(|(i, row)| if row.is_empty() { None } else { Some(i) })
        .collect();
    if active_positions.len() < config.min_topic_docs.max(2) {
        return Vec::new();
    }

    let compact_counts: Vec<&[(usize, usize)]> = active_positions
        .iter()
        .map(|&i| doc_term_counts[i].as_slice())
        .collect();
    let n_active = compact_counts.len();

    // Adaptive K scaled conservatively with corpus size.
    let num_topics = ((n_active + 1) / 3).clamp(MIN_TOPICS, MAX_TOPICS.min(vocab_size));

    let mut rng = SplitMix64::new(DEFAULT_SEED);
    let lda = fit_lda(&compact_counts, vocab_size, num_topics, config, &mut rng);
    let ntm = fit_ntm(&compact_counts, vocab_size, num_topics, config, &mut rng);

    // Align NTM topic indices to LDA topics using greedy cosine similarity over word distributions.
    let ntm_to_lda = align_topics(&lda.phi, &ntm.phi);

    let lda_w = config.lda_weight.clamp(0.0, 1.0);
    let ntm_w = 1.0 - lda_w;

    // Assign each active doc to its strongest aligned latent topic.
    let mut members_by_topic: Vec<Vec<(usize, f64, f64, f64)>> = vec![Vec::new(); num_topics];
    for (local_d, &orig_pos) in active_positions.iter().enumerate() {
        let mut best_k = 0usize;
        let mut best_prob = -1.0f64;
        let mut best_lda = 0.0f64;
        let mut best_ntm = 0.0f64;

        for k in 0..num_topics {
            let p_lda = lda.theta[local_d][k];
            let p_ntm = ntm.theta[local_d][ntm_to_lda[k]];
            let fused = lda_w * p_lda + ntm_w * p_ntm;
            if fused > best_prob {
                best_prob = fused;
                best_k = k;
                best_lda = p_lda;
                best_ntm = p_ntm;
            }
        }

        if best_prob >= config.min_assignment_prob {
            members_by_topic[best_k].push((
                docs[orig_pos].global_idx,
                best_prob,
                best_lda,
                best_ntm,
            ));
        }
    }

    let mut topics = Vec::new();
    for (k, mut members) in members_by_topic.into_iter().enumerate() {
        if members.len() < config.min_topic_docs {
            continue;
        }
        members.sort_by_key(|(idx, _, _, _)| *idx);

        let ntm_k = ntm_to_lda[k];
        let mut word_scores: Vec<(usize, f64)> = (0..vocab_size)
            .map(|w| (w, lda_w * lda.phi[k][w] + ntm_w * ntm.phi[ntm_k][w]))
            .collect();
        word_scores.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| vocab[a.0].cmp(&vocab[b.0])));

        let top_terms: Vec<String> = word_scores
            .into_iter()
            .filter_map(|(w, _)| {
                let term = &vocab[w];
                if is_weak_topic_term(term) {
                    None
                } else {
                    Some(term.clone())
                }
            })
            .take(4)
            .collect();

        if top_terms.is_empty() {
            continue;
        }

        let label = top_terms
            .iter()
            .take(2)
            .map(|t| title_case_term(t))
            .collect::<Vec<_>>()
            .join(" ");
        let slug = sanitize_slug(&label);

        let count_f = members.len() as f64;
        let confidence = (members.iter().map(|m| m.1).sum::<f64>() / count_f).clamp(0.0, 1.0);
        let lda_score = (members.iter().map(|m| m.2).sum::<f64>() / count_f).clamp(0.0, 1.0);
        let ntm_score = (members.iter().map(|m| m.3).sum::<f64>() / count_f).clamp(0.0, 1.0);
        let member_indices = members.into_iter().map(|m| m.0).collect();

        topics.push(DiscoveredTopic {
            topic_key: format!("topic_model_{slug}"),
            label,
            member_indices,
            confidence,
            top_terms,
            lda_score,
            ntm_score,
        });
    }

    topics.sort_by(|a, b| a.topic_key.cmp(&b.topic_key));
    topics
}

fn build_corpus_matrix(docs: &[TopicDocument<'_>]) -> (Vec<String>, Vec<Vec<(usize, usize)>>) {
    let mut doc_freq: BTreeMap<String, usize> = BTreeMap::new();
    let mut total_weight: BTreeMap<String, f64> = BTreeMap::new();

    for doc in docs {
        for (term, &w) in doc.weighted_terms {
            if w <= 0.0 || is_weak_topic_term(term) {
                continue;
            }
            *doc_freq.entry(term.clone()).or_insert(0) += 1;
            *total_weight.entry(term.clone()).or_insert(0.0) += w;
        }
    }

    // Prefer terms appearing in >= 2 documents so topics reflect shared themes.
    let mut candidates: Vec<(String, usize, f64)> = doc_freq
        .into_iter()
        .filter_map(|(term, df)| {
            if df >= 2 {
                let tw = total_weight.get(&term).copied().unwrap_or(0.0);
                Some((term, df, tw))
            } else {
                None
            }
        })
        .collect();

    candidates.sort_by(|a, b| {
        b.1.cmp(&a.1)
            .then_with(|| b.2.total_cmp(&a.2))
            .then_with(|| a.0.cmp(&b.0))
    });
    candidates.truncate(MAX_VOCAB_SIZE);

    let vocab: Vec<String> = candidates.into_iter().map(|(t, _, _)| t).collect();
    let term_to_id: BTreeMap<&str, usize> = vocab
        .iter()
        .enumerate()
        .map(|(i, t)| (t.as_str(), i))
        .collect();

    let mut matrix = Vec::with_capacity(docs.len());
    for doc in docs {
        let mut row: Vec<(usize, usize)> = Vec::new();
        for (term, &w) in doc.weighted_terms {
            if let Some(&tid) = term_to_id.get(term.as_str()) {
                let count = (w.round() as usize).clamp(1, MAX_TERM_COUNT_PER_DOC);
                row.push((tid, count));
            }
        }
        row.sort_unstable_by_key(|(tid, _)| *tid);
        matrix.push(row);
    }

    (vocab, matrix)
}

/// Collapsed Gibbs Sampling for Latent Dirichlet Allocation (LDA).
fn fit_lda(
    docs: &[&[(usize, usize)]],
    vocab_size: usize,
    k: usize,
    config: &TopicModelConfig,
    rng: &mut SplitMix64,
) -> FittedModel {
    let n_docs = docs.len();
    let alpha = (50.0 / k as f64).clamp(0.15, 0.8);
    let beta = 0.05;
    let beta_v = beta * vocab_size as f64;

    let mut n_dk = vec![vec![0usize; k]; n_docs];
    let mut n_kw = vec![vec![0usize; vocab_size]; k];
    let mut n_k = vec![0usize; k];
    let mut assignments: Vec<Vec<(usize, usize)>> = Vec::with_capacity(n_docs);

    // Deterministic random initialization.
    for (d, row) in docs.iter().enumerate() {
        let mut tokens = Vec::new();
        for &(w, cnt) in *row {
            for _ in 0..cnt {
                let topic = (rng.next_u64() as usize) % k;
                n_dk[d][topic] += 1;
                n_kw[topic][w] += 1;
                n_k[topic] += 1;
                tokens.push((w, topic));
            }
        }
        assignments.push(tokens);
    }

    let mut probs = vec![0.0f64; k];
    let iters = config.lda_iterations.max(1);
    for _ in 0..iters {
        for (d, tokens) in assignments.iter_mut().enumerate() {
            for (w, topic_ref) in tokens.iter_mut() {
                let old_k = *topic_ref;
                n_dk[d][old_k] -= 1;
                n_kw[old_k][*w] -= 1;
                n_k[old_k] -= 1;

                let mut sum = 0.0;
                for t in 0..k {
                    let p = (n_dk[d][t] as f64 + alpha)
                        * ((n_kw[t][*w] as f64 + beta) / (n_k[t] as f64 + beta_v));
                    probs[t] = p;
                    sum += p;
                }

                let mut draw = rng.next_f64() * sum;
                let mut new_k = k - 1;
                for (t, &p) in probs.iter().enumerate() {
                    if draw <= p {
                        new_k = t;
                        break;
                    }
                    draw -= p;
                }

                *topic_ref = new_k;
                n_dk[d][new_k] += 1;
                n_kw[new_k][*w] += 1;
                n_k[new_k] += 1;
            }
        }
    }

    let k_alpha = k as f64 * alpha;
    let theta: Vec<Vec<f64>> = n_dk
        .iter()
        .map(|row| {
            let total: f64 = row.iter().map(|&c| c as f64).sum::<f64>() + k_alpha;
            row.iter().map(|&c| (c as f64 + alpha) / total).collect()
        })
        .collect();

    let phi: Vec<Vec<f64>> = n_kw
        .iter()
        .enumerate()
        .map(|(t, row)| {
            let denom = n_k[t] as f64 + beta_v;
            row.iter().map(|&c| (c as f64 + beta) / denom).collect()
        })
        .collect();

    FittedModel { theta, phi }
}

/// Lightweight ProdLDA-style Neural Topic Model (Bag-of-Words softmax autoencoder)
/// trained with analytical backpropagation gradients.
fn fit_ntm(
    docs: &[&[(usize, usize)]],
    vocab_size: usize,
    k: usize,
    config: &TopicModelConfig,
    rng: &mut SplitMix64,
) -> FittedModel {
    let h_dim = config.ntm_hidden_dim.clamp(4, 32);
    let lr = config.ntm_learning_rate.clamp(0.01, 0.5);
    let l2 = 1e-3;

    let scale_enc = (1.0 / (vocab_size + h_dim) as f64).sqrt();
    let scale_mu = (1.0 / (h_dim + k) as f64).sqrt();
    let scale_dec = (1.0 / (k + vocab_size) as f64).sqrt();

    let mut w_enc = init_matrix(h_dim, vocab_size, scale_enc, rng);
    let mut b_enc = vec![0.0f64; h_dim];
    let mut w_mu = init_matrix(k, h_dim, scale_mu, rng);
    let mut b_mu = vec![0.0f64; k];
    let mut w_dec = init_matrix(k, vocab_size, scale_dec, rng);

    let mut h = vec![0.0f64; h_dim];
    let mut logits_z = vec![0.0f64; k];
    let mut logits_x = vec![0.0f64; vocab_size];
    let mut grad_theta = vec![0.0f64; k];
    let mut grad_z = vec![0.0f64; k];
    let mut grad_h = vec![0.0f64; h_dim];

    let epochs = config.ntm_epochs.max(1);
    for _ in 0..epochs {
        for row in docs {
            let total_cnt: f64 = row.iter().map(|&(_, c)| c as f64).sum();
            if total_cnt <= 0.0 {
                continue;
            }

            // Forward: x -> h = tanh(W_enc * x + b_enc)
            for j in 0..h_dim {
                let mut acc = b_enc[j];
                for &(w, cnt) in *row {
                    acc += w_enc[j][w] * (cnt as f64 / total_cnt);
                }
                h[j] = acc.tanh();
            }

            // Latent topic logits: z = W_mu * h + b_mu; theta = softmax(z)
            for t in 0..k {
                let mut acc = b_mu[t];
                for (j, &hj) in h.iter().enumerate() {
                    acc += w_mu[t][j] * hj;
                }
                logits_z[t] = acc;
            }
            let theta = softmax(&logits_z);

            // Decoder: x_hat = softmax(theta^T * W_dec)
            for v in 0..vocab_size {
                let mut acc = 0.0;
                for (t, &th) in theta.iter().enumerate() {
                    acc += th * w_dec[t][v];
                }
                logits_x[v] = acc;
            }
            let x_hat = softmax(&logits_x);

            // Reconstruction gradient dL/d(logits_x) = x_hat - x_norm
            let mut grad_x = x_hat;
            for &(w, cnt) in *row {
                grad_x[w] -= cnt as f64 / total_cnt;
            }

            // Backprop into theta and decoder weights
            for t in 0..k {
                let mut gt = 0.0;
                let th = theta[t];
                for (v, &gx) in grad_x.iter().enumerate() {
                    gt += gx * w_dec[t][v];
                    w_dec[t][v] -= lr * (th * gx + l2 * w_dec[t][v]);
                }
                grad_theta[t] = gt;
            }

            // Softmax Jacobian: dL/dz_t = theta_t * (dL/dtheta_t - sum_j theta_j * dL/dtheta_j)
            let dot: f64 = theta
                .iter()
                .zip(grad_theta.iter())
                .map(|(a, b)| a * b)
                .sum();
            for t in 0..k {
                grad_z[t] = theta[t] * (grad_theta[t] - dot);
            }

            // Backprop into W_mu, b_mu, and h
            grad_h.fill(0.0);
            for t in 0..k {
                let gz = grad_z[t];
                b_mu[t] -= lr * gz;
                for j in 0..h_dim {
                    grad_h[j] += gz * w_mu[t][j];
                    w_mu[t][j] -= lr * (gz * h[j] + l2 * w_mu[t][j]);
                }
            }

            // Backprop through tanh into W_enc, b_enc
            for j in 0..h_dim {
                let gh = grad_h[j] * (1.0 - h[j] * h[j]);
                b_enc[j] -= lr * gh;
                for &(w, cnt) in *row {
                    let xw = cnt as f64 / total_cnt;
                    w_enc[j][w] -= lr * (gh * xw + l2 * w_enc[j][w]);
                }
            }
        }
    }

    // Final inference pass for theta.
    let mut theta_out = Vec::with_capacity(docs.len());
    for row in docs {
        let total_cnt: f64 = row.iter().map(|&(_, c)| c as f64).sum();
        for j in 0..h_dim {
            let mut acc = b_enc[j];
            for &(w, cnt) in *row {
                acc += w_enc[j][w] * (cnt as f64 / total_cnt);
            }
            h[j] = acc.tanh();
        }
        for t in 0..k {
            let mut acc = b_mu[t];
            for (j, &hj) in h.iter().enumerate() {
                acc += w_mu[t][j] * hj;
            }
            logits_z[t] = acc;
        }
        theta_out.push(softmax(&logits_z));
    }

    // Decoder rows converted to proper topic-word probability distributions.
    let phi_out: Vec<Vec<f64>> = w_dec.iter().map(|row| softmax(row)).collect();

    FittedModel {
        theta: theta_out,
        phi: phi_out,
    }
}

fn align_topics(lda_phi: &[Vec<f64>], ntm_phi: &[Vec<f64>]) -> Vec<usize> {
    let k = lda_phi.len();
    let mut pairs: Vec<(usize, usize, f64)> = Vec::with_capacity(k * k);
    for (i, a) in lda_phi.iter().enumerate() {
        for (j, b) in ntm_phi.iter().enumerate() {
            pairs.push((i, j, dense_cosine(a, b)));
        }
    }
    pairs.sort_by(|x, y| {
        y.2.total_cmp(&x.2)
            .then_with(|| x.0.cmp(&y.0))
            .then_with(|| x.1.cmp(&y.1))
    });

    let mut lda_used = vec![false; k];
    let mut ntm_used = vec![false; k];
    let mut mapping = vec![0usize; k];
    for (i, j, _) in pairs {
        if !lda_used[i] && !ntm_used[j] {
            mapping[i] = j;
            lda_used[i] = true;
            ntm_used[j] = true;
        }
    }
    mapping
}

fn init_matrix(rows: usize, cols: usize, scale: f64, rng: &mut SplitMix64) -> Vec<Vec<f64>> {
    (0..rows)
        .map(|_| (0..cols).map(|_| (rng.next_f64() * 2.0 - 1.0) * scale).collect())
        .collect()
}

fn softmax(logits: &[f64]) -> Vec<f64> {
    let max = logits
        .iter()
        .copied()
        .fold(f64::NEG_INFINITY, f64::max);
    let mut exps: Vec<f64> = logits.iter().map(|&v| (v - max).exp()).collect();
    let sum: f64 = exps.iter().sum();
    if sum > 0.0 {
        for e in &mut exps {
            *e /= sum;
        }
    } else if !exps.is_empty() {
        let u = 1.0 / exps.len() as f64;
        exps.fill(u);
    }
    exps
}

fn dense_cosine(a: &[f64], b: &[f64]) -> f64 {
    let mut dot = 0.0;
    let mut na = 0.0;
    let mut nb = 0.0;
    for (&x, &y) in a.iter().zip(b.iter()) {
        dot += x * y;
        na += x * x;
        nb += y * y;
    }
    let denom = na.sqrt() * nb.sqrt();
    if denom > 0.0 { dot / denom } else { 0.0 }
}

fn is_weak_topic_term(term: &str) -> bool {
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
            | "문서"
            | "파일"
            | "자료"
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

fn sanitize_slug(raw: &str) -> String {
    let mut out = String::new();
    for ch in raw.chars() {
        if ch.is_alphanumeric() {
            for low in ch.to_lowercase() {
                out.push(low);
            }
        } else if !out.ends_with('_') && !out.is_empty() {
            out.push('_');
        }
    }
    let trimmed = out.trim_matches('_');
    if trimmed.is_empty() {
        "topic".to_string()
    } else {
        trimmed.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc_terms(terms: &[(&str, f64)]) -> BTreeMap<String, f64> {
        terms.iter().map(|&(k, v)| (k.to_string(), v)).collect()
    }

    #[test]
    fn lda_ntm_discovers_coherent_latent_topics_deterministically() {
        let corpus = vec![
            doc_terms(&[("이력서", 4.0), ("포트폴리오", 3.0), ("경력", 2.0)]),
            doc_terms(&[("이력서", 4.0), ("자기소개서", 3.0), ("경력", 2.0)]),
            doc_terms(&[("포트폴리오", 4.0), ("이력서", 2.0), ("경력", 2.0)]),
            doc_terms(&[("보안점검", 4.0), ("취약점", 3.0), ("방화벽", 2.0)]),
            doc_terms(&[("보안점검", 3.0), ("취약점", 4.0), ("방화벽", 2.0)]),
            doc_terms(&[("취약점", 4.0), ("방화벽", 3.0), ("보안점검", 2.0)]),
        ];
        let docs: Vec<TopicDocument<'_>> = corpus
            .iter()
            .enumerate()
            .map(|(i, terms)| TopicDocument {
                global_idx: i,
                weighted_terms: terms,
            })
            .collect();

        let cfg = TopicModelConfig::default();
        let topics_a = discover_topics_lda_ntm(&docs, &cfg);
        let topics_b = discover_topics_lda_ntm(&docs, &cfg);

        assert_eq!(topics_a.len(), 2);
        // Deterministic output across repeated invocations.
        assert_eq!(topics_a[0].topic_key, topics_b[0].topic_key);
        assert_eq!(topics_a[0].member_indices, topics_b[0].member_indices);
        assert_eq!(topics_a[1].member_indices, topics_b[1].member_indices);

        let group_sets: Vec<&[usize]> = topics_a
            .iter()
            .map(|t| t.member_indices.as_slice())
            .collect();
        assert!(group_sets.contains(&&[0, 1, 2][..]));
        assert!(group_sets.contains(&&[3, 4, 5][..]));
    }

    #[test]
    fn lda_ntm_skips_tiny_or_empty_corpus_safely() {
        let empty: Vec<TopicDocument<'_>> = Vec::new();
        assert!(discover_topics_lda_ntm(&empty, &TopicModelConfig::default()).is_empty());

        let one = doc_terms(&[("단일문서", 3.0)]);
        let docs = vec![TopicDocument {
            global_idx: 0,
            weighted_terms: &one,
        }];
        assert!(discover_topics_lda_ntm(&docs, &TopicModelConfig::default()).is_empty());
    }
}
