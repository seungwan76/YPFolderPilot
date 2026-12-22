//! Topic grouping enforcing single membership, `Medium` policy, user overrides,
//! format-first `<NN>. <Format>/<Topic>/` hierarchy, and the mandatory minimum-2-items rule.

use crate::{
    config::{MediumDefaultAction, RerunMode},
    models::{
        ClassificationResult, ConfidenceTier, EntryType, PlanningOptions, RESOURCES_TOPIC_KEY,
        ScannedItem, UserOverride,
    },
    organizer::naming::{
        UNNUMBERED_FALLBACK_FOLDER, allocate_unique_folder_name, enforce_johnny_decimal_path,
        format_topic_folder, normalize_johnny_decimal_path, numbering_width,
        parse_managed_folder_number, sanitize_windows_name,
    },
    scanner::{
        RESOURCES_FOLDER_NAME, is_generic_dump_folder, is_resources_folder, is_year_folder_name,
    },
};
use std::collections::{BTreeMap, BTreeSet};

/// Final group assignment computed for a single eligible move unit.
#[derive(Debug, Clone)]
pub struct GroupedAssignment {
    /// Corresponding `file_metadata.id`.
    pub file_meta_id: String,
    /// Assigned topic key (`RESOURCES_TOPIC_KEY` for `00. Resources`).
    pub topic_key: String,
    /// Final Windows-safe folder path (`"00. Resources"`, `"01. PDF/IEEE"`, or `"01. Topic Name"`).
    pub folder_name: String,
    /// Classification confidence tier (if classified).
    pub confidence_tier: Option<ConfidenceTier>,
    /// True if manually altered by user override.
    pub user_override: bool,
    /// False if excluded by user override.
    pub enabled: bool,
    /// Optional warning code (`MEDIUM_CONFIDENCE`, `SINGLETON_GROUP`).
    pub warning_code: Option<String>,
    /// Optional warning explanation.
    pub warning_message: Option<String>,
    /// Optional rule-suggested destination filename (e.g. EXIF date prefix rename template).
    pub suggested_filename: Option<String>,
}

/// Complete grouping output containing assigned folder names and metadata.
#[derive(Debug, Clone)]
pub struct GroupingOutput {
    /// Per-item single-membership assignments ordered deterministically.
    pub assignments: Vec<GroupedAssignment>,
    /// Mapping `topic_key -> (folder_name, is_existing_managed)`.
    pub topic_folders: BTreeMap<String, (String, bool)>,
    /// True if `00. Resources` already exists on disk under `Incremental` mode.
    pub resources_exists: bool,
}

/// Maps a file extension (lowercase, without leading dot) to its canonical
/// `(sort_order, folder_label)` format bucket.
#[must_use]
pub fn format_bucket_for_extension(ext: Option<&str>) -> Option<(usize, &'static str)> {
    let lower = ext?.trim().to_ascii_lowercase();
    match lower.as_str() {
        "pdf" => Some((0, "PDF")),
        "md" | "markdown" => Some((1, "Markdown")),
        "doc" | "docx" | "odt" | "rtf" | "hwp" | "hwpx" => Some((2, "Word")),
        "xls" | "xlsx" | "ods" | "csv" | "tsv" => Some((3, "Excel")),
        "ppt" | "pptx" | "odp" | "key" => Some((4, "PowerPoint")),
        "txt" | "log" => Some((5, "Text")),
        "png" | "jpg" | "jpeg" | "gif" | "bmp" | "webp" | "svg" | "heic" | "tif" | "tiff" => {
            Some((6, "Images"))
        }
        "mp4" | "mov" | "avi" | "mkv" | "wmv" | "webm" => Some((7, "Videos")),
        "mp3" | "wav" | "m4a" | "flac" | "ogg" => Some((8, "Audio")),
        "c" | "h" | "cpp" | "hpp" | "cc" | "rs" | "py" | "js" | "ts" | "tsx" | "jsx" | "java"
        | "go" | "dts" | "dtsi" | "ko" | "sql" | "sh" | "ps1" => Some((9, "Code")),
        "json" | "yaml" | "yml" | "toml" | "xml" | "ini" | "html" | "htm" => Some((10, "Data")),
        "zip" | "7z" | "rar" | "tar" | "gz" | "bz2" | "xz" => Some((11, "Archives")),
        "exe" | "msi" | "msix" | "dmg" | "pkg" | "apk" => Some((12, "Installers")),
        _ => None,
    }
}

struct DraftEntry {
    file_meta_id: String,
    topic_key: String,
    raw_topic_key: String,
    format_bucket: Option<(usize, String)>,
    tsy_parent_key: Option<String>,
    tsy_parent_label: Option<String>,
    tsy_subtopic: Option<String>,
    tsy_year: Option<String>,
    label: String,
    is_dir: bool,
    tier: Option<ConfidenceTier>,
    user_override: bool,
    manually_assigned: bool,
    enabled: bool,
    warn_code: Option<String>,
    warn_msg: Option<String>,
    suggested_filename: Option<String>,
}

/// Groups classified items enforcing single membership, overrides, ADR-06 `Medium` handling,
/// ADR-02 `Incremental` folder numbering reuse, optional `<NN>. <Format>/<Topic>/` hierarchy,
/// and the strict minimum-2-items rule.
#[must_use]
pub fn group_items(
    scan_items: &[ScannedItem],
    classifications: &[ClassificationResult],
    overrides: &[UserOverride],
    options: &PlanningOptions,
) -> GroupingOutput {
    let class_by_id: BTreeMap<&str, &ClassificationResult> = classifications
        .iter()
        .map(|c| (c.file_meta_id.as_str(), c))
        .collect();
    let override_by_id: BTreeMap<&str, &UserOverride> = overrides
        .iter()
        .map(|o| (o.file_meta_id.as_str(), o))
        .collect();

    let fallback_folder_name = options
        .fallback_folder
        .as_deref()
        .map(|s| enforce_johnny_decimal_path(s, UNNUMBERED_FALLBACK_FOLDER))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| RESOURCES_FOLDER_NAME.to_string());
    let unnumbered_fallback_name = options
        .unnumbered_fallback_folder
        .as_deref()
        .or(options.fallback_folder.as_deref())
        .map(|s| enforce_johnny_decimal_path(s, UNNUMBERED_FALLBACK_FOLDER))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| UNNUMBERED_FALLBACK_FOLDER.to_string());
    let use_tsy = options.topic_subtopic_year_mode
        && !options.group_by_format
        && !options.direct_taxonomy_mode;

    // Ensure deterministic order and strict single membership per `file_meta_id`.
    let mut seen_ids: BTreeSet<&str> = BTreeSet::new();
    let mut draft_items: Vec<DraftEntry> = Vec::new();

    let mut sorted_items: Vec<&ScannedItem> = scan_items.iter().collect();
    sorted_items.sort_by(|a, b| a.relative_path.cmp(&b.relative_path));

    for item in sorted_items {
        if !seen_ids.insert(item.id.as_str()) {
            continue;
        }
        let class_opt = class_by_id.get(item.id.as_str()).copied();
        let ov_opt = override_by_id.get(item.id.as_str()).copied();

        let enabled = ov_opt.and_then(|o| o.enabled).unwrap_or(true);
        let user_override = ov_opt.is_some();
        let manually_assigned = ov_opt.and_then(|o| o.target_topic_key.as_deref()).is_some();
        let tier = class_opt.map(|c| c.confidence_tier);
        let is_dir = item.entry_type == EntryType::Dir;
        let format_bucket: Option<(usize, String)> = if options.group_by_format && !is_dir {
            crate::classifier::rules_md::match_custom_format(
                item.extension.as_deref(),
                &options.custom_format_rules,
            )
            .or_else(|| {
                format_bucket_for_extension(item.extension.as_deref())
                    .map(|(idx, lbl)| (idx + options.custom_format_rules.len(), lbl.to_string()))
            })
        } else {
            None
        };

        // Initial raw topic key + label before format scoping and minimum-2 check.
        let (mut raw_key, mut label, mut warn_code, mut warn_msg) = if let Some(forced_key) =
            ov_opt.and_then(|o| o.target_topic_key.as_deref())
        {
            if forced_key == RESOURCES_TOPIC_KEY {
                (
                    RESOURCES_TOPIC_KEY.to_string(),
                    fallback_folder_name.clone(),
                    None,
                    None,
                )
            } else {
                let lbl = options
                    .topic_label_hints
                    .get(forced_key)
                    .cloned()
                    .or_else(|| class_opt.and_then(|c| c.topic_label.clone()))
                    .unwrap_or_else(|| forced_key.to_string());
                (forced_key.to_string(), lbl, None, None)
            }
        } else if let Some(c) = class_opt {
            match (c.confidence_tier, &c.topic_key, &c.topic_label) {
                (ConfidenceTier::High, Some(k), Some(l)) => (k.clone(), l.clone(), None, None),
                (ConfidenceTier::Medium, Some(k), Some(l)) => match options.medium_default_action {
                    MediumDefaultAction::TopicWithWarning => (
                        k.clone(),
                        l.clone(),
                        Some("MEDIUM_CONFIDENCE".to_string()),
                        Some("Medium confidence — please review placement in Preview".to_string()),
                    ),
                    MediumDefaultAction::KeepInResources => (
                        RESOURCES_TOPIC_KEY.to_string(),
                        RESOURCES_FOLDER_NAME.to_string(),
                        Some("MEDIUM_HELD_IN_RESOURCES".to_string()),
                        Some(
                            "Medium confidence — held in 00. Resources by conservative policy"
                                .to_string(),
                        ),
                    ),
                },
                _ => (
                    RESOURCES_TOPIC_KEY.to_string(),
                    RESOURCES_FOLDER_NAME.to_string(),
                    None,
                    None,
                ),
            }
        } else {
            (
                RESOURCES_TOPIC_KEY.to_string(),
                RESOURCES_FOLDER_NAME.to_string(),
                None,
                None,
            )
        };

        if !enabled {
            raw_key = RESOURCES_TOPIC_KEY.to_string();
            label = RESOURCES_FOLDER_NAME.to_string();
            warn_code = None;
            warn_msg = None;
        }

        // Scope auto-classified files by format bucket when `group_by_format` is active,
        // or by `Topic / SubTopic / Year` when `topic_subtopic_year_mode` is active.
        let mut tsy_parent_key: Option<String> = None;
        let mut tsy_parent_label: Option<String> = None;
        let mut tsy_subtopic: Option<String> = None;
        let mut tsy_year: Option<String> = None;
        let (topic_key, active_bucket) = if !enabled
            || manually_assigned
            || raw_key == RESOURCES_TOPIC_KEY
        {
            (raw_key.clone(), None)
        } else if options.group_by_format {
            if let Some(bucket) = format_bucket {
                (format!("fmt::{}::{raw_key}", bucket.1), Some(bucket))
            } else {
                (raw_key.clone(), None)
            }
        } else if use_tsy {
            // Option C (Hybrid): if a file lives inside a non-generic organized subfolder
            // tree (`<Topic>/<SubTopic>/file`), inherit `<Topic>` as its parent topic and
            // `<SubTopic>` as its subtopic so sibling subfolder files stay together.
            let (p_key, p_label, sub, inherited_year) =
                match derive_inherited_folder_topic(&item.relative_path) {
                    Some((fk, fl, fsub, fyr)) => (fk, fl, fsub, fyr),
                    None => {
                        let (tk, tl, ts) =
                            derive_topic_and_subtopic(&raw_key, &label, class_opt);
                        (tk, tl, ts, None)
                    }
                };
            let yr = inherited_year.or_else(|| extract_year_from_rfc3339(item.modified_at.as_deref()));
            let sub_clean = sanitize_windows_name(&sub);
            let composite = if let Some(ref y) = yr {
                format!("tsy::{p_key}::{sub_clean}::{y}")
            } else {
                format!("tsy::{p_key}::{sub_clean}")
            };
            tsy_parent_key = Some(p_key);
            tsy_parent_label = Some(p_label);
            tsy_subtopic = Some(sub_clean);
            tsy_year = yr;
            (composite, None)
        } else {
            (raw_key.clone(), None)
        };

        let suggested_filename = if manually_assigned {
            None
        } else {
            class_opt.and_then(|c| c.evidence.suggested_filename.clone())
        };
        draft_items.push(DraftEntry {
            file_meta_id: item.id.clone(),
            topic_key,
            raw_topic_key: raw_key,
            format_bucket: active_bucket,
            tsy_parent_key,
            tsy_parent_label,
            tsy_subtopic,
            tsy_year,
            label,
            is_dir,
            tier,
            user_override,
            manually_assigned,
            enabled,
            warn_code,
            warn_msg,
            suggested_filename,
        });
    }

    // In format-grouped mode, attach an AtomicFolder (no single extension) to the sole
    // matching format bucket if one exists so e.g. `이력서/` joins matching `.txt` resumes.
    if options.group_by_format {
        type FormatBucket = (usize, String);
        let mut raw_to_fmt_keys: BTreeMap<String, BTreeSet<(String, FormatBucket)>> =
            BTreeMap::new();
        for entry in &draft_items {
            if entry.enabled
                && !entry.is_dir
                && let Some(bucket) = entry.format_bucket.clone()
            {
                raw_to_fmt_keys
                    .entry(entry.raw_topic_key.clone())
                    .or_default()
                    .insert((entry.topic_key.clone(), bucket));
            }
        }
        for entry in &mut draft_items {
            if entry.enabled
                && entry.is_dir
                && !entry.manually_assigned
                && entry.raw_topic_key != RESOURCES_TOPIC_KEY
                && let Some(matches) = raw_to_fmt_keys.get(&entry.raw_topic_key)
                && matches.len() == 1
                && let Some((fmt_key, bucket)) = matches.iter().next()
            {
                entry.topic_key = fmt_key.clone();
                entry.format_bucket = Some(bucket.clone());
            }
        }
    }

    // Count enabled items per topic key, collect labels, and track manually assigned topics.
    let mut topic_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut topic_labels: BTreeMap<String, String> = BTreeMap::new();
    let mut topic_buckets: BTreeMap<String, (usize, String)> = BTreeMap::new();
    let mut manual_topic_keys: BTreeSet<String> = BTreeSet::new();

    for entry in &draft_items {
        if entry.enabled && entry.topic_key != RESOURCES_TOPIC_KEY {
            *topic_counts.entry(entry.topic_key.clone()).or_insert(0) += 1;
            if let Some(hint) = options.topic_label_hints.get(&entry.topic_key)
                && !hint.trim().is_empty()
            {
                topic_labels
                    .entry(entry.topic_key.clone())
                    .or_insert_with(|| hint.trim().to_string());
            } else {
                topic_labels
                    .entry(entry.topic_key.clone())
                    .or_insert_with(|| entry.label.clone());
            }
            if let Some(bucket) = entry.format_bucket.clone() {
                topic_buckets
                    .entry(entry.topic_key.clone())
                    .or_insert(bucket);
            }
            if entry.manually_assigned {
                manual_topic_keys.insert(entry.topic_key.clone());
            }
        }
    }

    // Strict minimum-group-size rule: demote auto-classified small groups into `00. Resources`.
    // In `topic_subtopic_year_mode`, evaluate `min_size` at the top-level Topic so files
    // sharing a topic stay grouped across subtopics and years.
    // Only explicit user manual overrides (`Preview`) are exempt so user-created 1-item folders persist.
    let min_size = options.min_group_size.max(1);
    let mut tsy_parent_counts: BTreeMap<String, usize> = BTreeMap::new();
    if use_tsy {
        for entry in &draft_items {
            if entry.enabled
                && entry.topic_key != RESOURCES_TOPIC_KEY
                && let Some(ref pk) = entry.tsy_parent_key
            {
                *tsy_parent_counts.entry(pk.clone()).or_insert(0) += 1;
            }
        }
    }
    let singleton_keys: BTreeSet<String> = if use_tsy {
        let mut keys = BTreeSet::new();
        for entry in &draft_items {
            if !entry.enabled || entry.topic_key == RESOURCES_TOPIC_KEY {
                continue;
            }
            if manual_topic_keys.contains(&entry.topic_key) {
                continue;
            }
            let effective_cnt = if let Some(ref pk) = entry.tsy_parent_key {
                tsy_parent_counts.get(pk).copied().unwrap_or(0)
            } else {
                topic_counts.get(&entry.topic_key).copied().unwrap_or(0)
            };
            if effective_cnt < min_size {
                keys.insert(entry.topic_key.clone());
            }
        }
        keys
    } else {
        topic_counts
            .iter()
            .filter_map(|(k, &cnt)| {
                if cnt < min_size && !manual_topic_keys.contains(k) {
                    Some(k.clone())
                } else {
                    None
                }
            })
            .collect()
    };

    for entry in &mut draft_items {
        if entry.enabled && singleton_keys.contains(&entry.topic_key) {
            let prev_label = entry.label.clone();
            entry.topic_key = RESOURCES_TOPIC_KEY.to_string();
            entry.format_bucket = None;
            entry.label = RESOURCES_FOLDER_NAME.to_string();
            entry.warn_code = Some("SINGLETON_GROUP".to_string());
            entry.warn_msg = Some(format!(
                "Topic '{prev_label}' had fewer than {min_size} items — kept in 00. Resources"
            ));
        }
    }

    // Optional cap on the number of top-level classification topic folders.
    // Keeps the largest topics (by item count, deterministic tie-break) and demotes overflow
    // auto-classified items to `fallback_folder_name` (`00. Resources` or rule fallback).
    if let Some(max_topics) = options.max_top_level_topics
        && max_topics >= 1
    {
        let mut cap_counts: BTreeMap<String, usize> = BTreeMap::new();
        let mut cap_labels: BTreeMap<String, String> = BTreeMap::new();
        let mut manual_cap_keys: BTreeSet<String> = BTreeSet::new();

        for entry in &draft_items {
            if !entry.enabled || entry.topic_key == RESOURCES_TOPIC_KEY {
                continue;
            }
            let cap_key = if use_tsy {
                entry
                    .tsy_parent_key
                    .clone()
                    .unwrap_or_else(|| entry.topic_key.clone())
            } else if options.direct_taxonomy_mode {
                let top = entry
                    .label
                    .split('/')
                    .next()
                    .unwrap_or(entry.label.as_str());
                top.to_string()
            } else {
                entry.topic_key.clone()
            };
            let cap_label = if use_tsy {
                entry
                    .tsy_parent_label
                    .clone()
                    .unwrap_or_else(|| entry.label.clone())
            } else {
                cap_key.clone()
            };
            *cap_counts.entry(cap_key.clone()).or_insert(0) += 1;
            cap_labels.entry(cap_key.clone()).or_insert(cap_label);
            if entry.manually_assigned {
                manual_cap_keys.insert(cap_key);
            }
        }

        if cap_counts.len() > max_topics {
            let mut ranked: Vec<(String, usize, String)> = cap_counts
                .into_iter()
                .filter(|(k, _)| !manual_cap_keys.contains(k))
                .map(|(k, cnt)| {
                    let lbl = cap_labels.remove(&k).unwrap_or_else(|| k.clone());
                    (k, cnt, lbl)
                })
                .collect();
            ranked.sort_by(|a, b| {
                b.1.cmp(&a.1)
                    .then_with(|| a.2.to_lowercase().cmp(&b.2.to_lowercase()))
                    .then_with(|| a.0.cmp(&b.0))
            });

            let allowed_auto = max_topics.saturating_sub(manual_cap_keys.len());
            let overflow_keys: BTreeSet<String> = ranked
                .into_iter()
                .skip(allowed_auto)
                .map(|(k, _, _)| k)
                .collect();

            if !overflow_keys.is_empty() {
                for entry in &mut draft_items {
                    if !entry.enabled || entry.topic_key == RESOURCES_TOPIC_KEY || entry.manually_assigned {
                        continue;
                    }
                    let cap_key = if use_tsy {
                        entry
                            .tsy_parent_key
                            .as_deref()
                            .unwrap_or(entry.topic_key.as_str())
                    } else if options.direct_taxonomy_mode {
                        entry
                            .label
                            .split('/')
                            .next()
                            .unwrap_or(entry.label.as_str())
                    } else {
                        entry.topic_key.as_str()
                    };
                    if overflow_keys.contains(cap_key) {
                        let prev_label = entry.label.clone();
                        entry.topic_key = RESOURCES_TOPIC_KEY.to_string();
                        entry.format_bucket = None;
                        entry.tsy_parent_key = None;
                        entry.tsy_parent_label = None;
                        entry.tsy_subtopic = None;
                        entry.tsy_year = None;
                        entry.label = RESOURCES_FOLDER_NAME.to_string();
                        entry.warn_code = Some("TOPIC_LIMIT_EXCEEDED".to_string());
                        entry.warn_msg = Some(format!(
                            "Topic '{prev_label}' exceeded top-level topic limit ({max_topics}) — kept in {fallback_folder_name}"
                        ));
                    }
                }
            }
        }
    }

    // Inspect existing managed folders for Incremental number reuse (ADR-02).
    // Track exact used numbers so high existing numbers (e.g. `98. ...`) do NOT force
    // new folders to jump to `099`, `100`, ... (3-digit numbering).
    let mut resources_exists = false;
    let mut existing_by_label_lower: BTreeMap<String, (usize, String)> = BTreeMap::new();
    let mut used_nums: BTreeSet<usize> = BTreeSet::new();
    let mut used_folder_names_lower: BTreeSet<String> = BTreeSet::new();
    used_folder_names_lower.insert(RESOURCES_FOLDER_NAME.to_lowercase());

    for existing in &options.existing_managed_folders {
        if is_resources_folder(existing) {
            resources_exists = true;
            continue;
        }
        if options.rerun_mode == RerunMode::Incremental
            && let Some((num, lbl)) = parse_managed_folder_number(existing)
        {
            used_nums.insert(num);
            used_folder_names_lower.insert(existing.to_lowercase());
            existing_by_label_lower.insert(lbl.to_lowercase(), (num, existing.clone()));
        }
    }

    let mut topic_folders: BTreeMap<String, (String, bool)> = BTreeMap::new();

    if options.group_by_format {
        // Collect surviving format buckets (only those with >= 1 surviving topic subfolder).
        let mut surviving_buckets: BTreeSet<(usize, String)> = BTreeSet::new();
        let mut flat_topics: Vec<(String, String)> = Vec::new();
        let mut fmt_topics: Vec<(String, (usize, String), String)> = Vec::new();

        for (key, cnt) in &topic_counts {
            if (*cnt < min_size && !manual_topic_keys.contains(key)) || singleton_keys.contains(key)
            {
                continue;
            }
            let lbl = topic_labels
                .get(key)
                .cloned()
                .unwrap_or_else(|| key.clone());
            if let Some(bucket) = topic_buckets.get(key) {
                surviving_buckets.insert(bucket.clone());
                fmt_topics.push((key.clone(), bucket.clone(), lbl));
            } else {
                flat_topics.push((key.clone(), lbl));
            }
        }

        flat_topics.sort_by(|a, b| {
            a.1.to_lowercase()
                .cmp(&b.1.to_lowercase())
                .then_with(|| a.0.cmp(&b.0))
        });

        let needed_new = surviving_buckets.len() + flat_topics.len();
        let estimated_max = estimate_max_assigned_num(needed_new, &used_nums);
        let width = numbering_width(estimated_max);
        let mut next_num: usize = 1;

        // Number surviving format buckets in canonical order (`01. PDF`, `02. Markdown`, ...).
        let mut bucket_folder_names: BTreeMap<String, (String, bool)> = BTreeMap::new();
        for (_, bucket_label) in surviving_buckets {
            let safe_lower = bucket_label.to_lowercase();
            if let Some((_, existing_name)) = existing_by_label_lower.get(&safe_lower) {
                bucket_folder_names.insert(bucket_label, (existing_name.clone(), true));
            } else {
                let assigned = next_available_num(&mut next_num, &mut used_nums);
                let desired = format_topic_folder(assigned, &bucket_label, width);
                let unique = allocate_unique_folder_name(&desired, &mut used_folder_names_lower);
                bucket_folder_names.insert(bucket_label, (unique, false));
            }
        }

        // Assign nested `<NN>. <Format>/<Topic>` paths (unless renamed explicitly to a full path).
        fmt_topics.sort_by(|a, b| a.1.0.cmp(&b.1.0).then_with(|| a.2.cmp(&b.2)));
        for (key, bucket, lbl) in fmt_topics {
            let (parent_name, _) = bucket_folder_names
                .get(&bucket.1)
                .cloned()
                .unwrap_or_else(|| (bucket.1.clone(), false));
            let safe_sub = sanitize_nested_rel_path(&lbl);
            let final_path = if lbl.contains('/') || lbl.contains('\\') {
                safe_sub
            } else {
                format!("{parent_name}/{safe_sub}")
            };
            topic_folders.insert(key, (final_path, false));
        }

        // Manual / non-format topics (e.g. custom folders added in Preview or extensionless dirs).
        for (key, lbl) in flat_topics {
            if lbl.contains('/') || lbl.contains('\\') {
                topic_folders.insert(key, (sanitize_nested_rel_path(&lbl), false));
                continue;
            }
            let safe_label_lower = sanitize_windows_name(&lbl).to_lowercase();
            if let Some((_, existing_name)) = existing_by_label_lower.get(&safe_label_lower) {
                topic_folders.insert(key, (existing_name.clone(), true));
            } else {
                let assigned = next_available_num(&mut next_num, &mut used_nums);
                let desired = format_topic_folder(assigned, &lbl, width);
                let unique = allocate_unique_folder_name(&desired, &mut used_folder_names_lower);
                topic_folders.insert(key, (unique, false));
            }
        }
    } else if options.direct_taxonomy_mode {
        // Direct taxonomy mode (`rules/para_jd.md` PARA-JD, `rules/사무용_RULES.md`, etc.):
        // normalize `숫자_폴더네임` -> `숫자. 폴더네임` and enforce Johnny.Decimal prefix;
        // unnumbered entries go to the rule's `unnumbered_fallback_folder` / `fallback_folder`
        // (defaulting to `30. Resources/99. Etc` only when unspecified).
        for (key, cnt) in &topic_counts {
            if (*cnt < min_size && !manual_topic_keys.contains(key)) || singleton_keys.contains(key)
            {
                continue;
            }
            let lbl = topic_labels
                .get(key)
                .cloned()
                .unwrap_or_else(|| key.clone());
            let clean_path = enforce_johnny_decimal_path(&lbl, &unnumbered_fallback_name);
            topic_folders.insert(key.clone(), (clean_path, false));
        }
    } else if use_tsy {
        // Default 3-level hierarchy: `<NN>. <Topic>/<SubTopic>/<YYYY>/`.
        // Apply `min_size` at the top-level Topic so files sharing a topic stay grouped
        // across subtopics/years while isolated singletons still go to `00. Resources/`.
        let mut parent_counts: BTreeMap<String, usize> = BTreeMap::new();
        let mut parent_labels: BTreeMap<String, String> = BTreeMap::new();
        let mut composite_meta: BTreeMap<String, (String, String, Option<String>)> =
            BTreeMap::new();
        let mut manual_topics: BTreeMap<String, String> = BTreeMap::new();

        for entry in &draft_items {
            if !entry.enabled || entry.topic_key == RESOURCES_TOPIC_KEY {
                continue;
            }
            if let (Some(pk), Some(pl), Some(sub)) = (
                &entry.tsy_parent_key,
                &entry.tsy_parent_label,
                &entry.tsy_subtopic,
            ) {
                *parent_counts.entry(pk.clone()).or_insert(0) += 1;
                parent_labels.entry(pk.clone()).or_insert_with(|| pl.clone());
                composite_meta
                    .entry(entry.topic_key.clone())
                    .or_insert_with(|| (pk.clone(), sub.clone(), entry.tsy_year.clone()));
            } else {
                let lbl = topic_labels
                    .get(&entry.topic_key)
                    .cloned()
                    .unwrap_or_else(|| entry.label.clone());
                manual_topics.entry(entry.topic_key.clone()).or_insert(lbl);
            }
        }

        let mut surviving_parents: Vec<(String, String)> = parent_counts
            .into_iter()
            .filter(|(_, cnt)| *cnt >= min_size)
            .map(|(pk, _)| {
                let lbl = parent_labels.remove(&pk).unwrap_or_else(|| pk.clone());
                (pk, lbl)
            })
            .collect();
        surviving_parents.sort_by(|a, b| {
            a.1.to_lowercase()
                .cmp(&b.1.to_lowercase())
                .then_with(|| a.0.cmp(&b.0))
        });

        let needed_new = surviving_parents.len() + manual_topics.len();
        let estimated_max = estimate_max_assigned_num(needed_new, &used_nums);
        let width = numbering_width(estimated_max);
        let mut next_num: usize = 1;
        let mut numbered_parents: BTreeMap<String, (String, bool)> = BTreeMap::new();

        for (pk, lbl) in surviving_parents {
            let safe_label_lower = sanitize_windows_name(&lbl).to_lowercase();
            if let Some((_, existing_name)) = existing_by_label_lower.get(&safe_label_lower) {
                numbered_parents.insert(pk, (existing_name.clone(), true));
            } else {
                let assigned = next_available_num(&mut next_num, &mut used_nums);
                let desired = format_topic_folder(assigned, &lbl, width);
                let unique = allocate_unique_folder_name(&desired, &mut used_folder_names_lower);
                numbered_parents.insert(pk, (unique, false));
            }
        }

        for (key, (pk, sub, year_opt)) in composite_meta {
            if let Some(override_lbl) = options.topic_label_hints.get(&key) {
                let clean = sanitize_nested_rel_path(override_lbl);
                if !clean.is_empty() {
                    topic_folders.insert(key, (clean, false));
                    continue;
                }
            }
            if let Some((parent_dir, existing)) = numbered_parents.get(&pk) {
                let full = match year_opt {
                    Some(y) if !y.is_empty() => format!("{parent_dir}/{sub}/{y}"),
                    _ => format!("{parent_dir}/{sub}"),
                };
                topic_folders.insert(key, (full, *existing));
            }
        }

        for (key, lbl) in manual_topics {
            if !manual_topic_keys.contains(&key)
                && topic_counts.get(&key).copied().unwrap_or(0) < min_size
            {
                continue;
            }
            if lbl.contains('/') || lbl.contains('\\') {
                topic_folders.insert(key, (sanitize_nested_rel_path(&lbl), false));
                continue;
            }
            let assigned = next_available_num(&mut next_num, &mut used_nums);
            let desired = format_topic_folder(assigned, &lbl, width);
            let unique = allocate_unique_folder_name(&desired, &mut used_folder_names_lower);
            topic_folders.insert(key, (unique, false));
        }
    } else {
        // Legacy flat mode: `01. Topic Name/`.
        let mut surviving_topics: Vec<(String, String)> = topic_counts
            .into_iter()
            .filter(|(k, cnt)| {
                (*cnt >= min_size || manual_topic_keys.contains(k)) && !singleton_keys.contains(k)
            })
            .map(|(k, _)| {
                let lbl = topic_labels.get(&k).cloned().unwrap_or_else(|| k.clone());
                (k, lbl)
            })
            .collect();
        surviving_topics.sort_by(|a, b| {
            a.1.to_lowercase()
                .cmp(&b.1.to_lowercase())
                .then_with(|| a.0.cmp(&b.0))
        });

        let estimated_max = estimate_max_assigned_num(surviving_topics.len(), &used_nums);
        let width = numbering_width(estimated_max);
        let mut next_num: usize = 1;

        for (key, label) in surviving_topics {
            let safe_label_lower = sanitize_windows_name(&label).to_lowercase();
            if let Some((_, existing_name)) = existing_by_label_lower.get(&safe_label_lower) {
                topic_folders.insert(key, (existing_name.clone(), true));
            } else {
                let assigned = next_available_num(&mut next_num, &mut used_nums);
                let desired = format_topic_folder(assigned, &label, width);
                let unique = allocate_unique_folder_name(&desired, &mut used_folder_names_lower);
                topic_folders.insert(key, (unique, false));
            }
        }
    }

    let assignments = draft_items
        .into_iter()
        .map(|entry| {
            let folder_name = if entry.topic_key == RESOURCES_TOPIC_KEY {
                fallback_folder_name.clone()
            } else {
                topic_folders
                    .get(&entry.topic_key)
                    .map(|(n, _)| n.clone())
                    .unwrap_or_else(|| fallback_folder_name.clone())
            };
            GroupedAssignment {
                file_meta_id: entry.file_meta_id,
                topic_key: entry.topic_key,
                folder_name,
                confidence_tier: entry.tier,
                user_override: entry.user_override,
                enabled: entry.enabled,
                warning_code: entry.warn_code,
                warning_message: entry.warn_msg,
                suggested_filename: entry.suggested_filename,
            }
        })
        .collect();

    GroupingOutput {
        assignments,
        topic_folders,
        resources_exists,
    }
}

fn sanitize_nested_rel_path(raw: &str) -> String {
    normalize_johnny_decimal_path(raw)
}

fn extract_year_from_rfc3339(raw: Option<&str>) -> Option<String> {
    let ts = raw?;
    if ts.len() >= 4 && ts[..4].chars().all(|c| c.is_ascii_digit()) {
        Some(ts[..4].to_string())
    } else {
        None
    }
}

/// Derives `(parent_topic_key, parent_label, subtopic_label)` for the default
/// 3-level `Topic / SubTopic / Year` hierarchy.
fn derive_topic_and_subtopic(
    raw_key: &str,
    label: &str,
    class_opt: Option<&ClassificationResult>,
) -> (String, String, String) {
    if raw_key.starts_with("std_") {
        return (
            "std_standards".to_string(),
            "기술 및 규격".to_string(),
            label.to_string(),
        );
    }
    if raw_key.starts_with("prefix_") || raw_key.starts_with("custom_prefix_") {
        return (
            "prefix_codes".to_string(),
            "문서 코드".to_string(),
            label.to_string(),
        );
    }

    let parent_lower = label.to_lowercase();
    let subtopic = class_opt
        .and_then(|c| {
            c.evidence
                .matched_keywords
                .iter()
                .filter(|kw| {
                    let t = kw.term.trim().to_lowercase();
                    t.chars().count() >= 2
                        && !is_extension_like_term(&t)
                        && !t.chars().all(|ch| ch.is_ascii_digit())
                        && !parent_lower.contains(&t)
                        && !t.contains(&parent_lower)
                })
                .max_by(|a, b| a.contribution.total_cmp(&b.contribution))
                .map(|kw| title_case_subtopic(&kw.term))
        })
        .unwrap_or_else(|| "일반".to_string());

    (raw_key.to_string(), label.to_string(), subtopic)
}

fn derive_inherited_folder_topic(
    relative_path: &str,
) -> Option<(String, String, String, Option<String>)> {
    let normalized = relative_path.replace('\\', "/");
    let parts: Vec<&str> = normalized
        .split('/')
        .filter(|s| !s.is_empty())
        .collect();
    // Require at least `<TopDir>/<SubDir>/<file>` so single flat folders still classify normally.
    if parts.len() < 3 {
        return None;
    }
    let raw_top = parts[0].trim();
    if raw_top.is_empty() || is_generic_dump_folder(raw_top) || is_resources_folder(raw_top) {
        return None;
    }
    let clean_top = parse_managed_folder_number(raw_top)
        .map(|(_, lbl)| lbl)
        .unwrap_or_else(|| raw_top.to_string());
    if clean_top.is_empty() || is_generic_dump_folder(&clean_top) {
        return None;
    }
    let raw_sub = parts[1].trim();
    let (sub_label, inherited_year) = if is_year_folder_name(raw_sub) {
        ("일반".to_string(), Some(raw_sub.to_string()))
    } else if raw_sub.is_empty() || is_generic_dump_folder(raw_sub) {
        ("일반".to_string(), None)
    } else {
        let maybe_yr = parts
            .get(2)
            .copied()
            .filter(|s| is_year_folder_name(s))
            .map(str::to_string);
        (raw_sub.to_string(), maybe_yr)
    };
    let slug: String = clean_top
        .chars()
        .map(|ch| {
            if ch.is_alphanumeric() {
                ch.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    let key = format!("folder::{}", slug.trim_matches('_'));
    Some((key, clean_top, sub_label, inherited_year))
}

fn title_case_subtopic(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_ascii() {
        let mut chars = trimmed.chars();
        match chars.next() {
            Some(first) => first.to_ascii_uppercase().to_string() + chars.as_str(),
            None => "일반".to_string(),
        }
    } else {
        trimmed.to_string()
    }
}

fn next_available_num(candidate: &mut usize, used: &mut BTreeSet<usize>) -> usize {
    while used.contains(candidate) {
        *candidate += 1;
    }
    let chosen = *candidate;
    used.insert(chosen);
    *candidate += 1;
    chosen
}

fn estimate_max_assigned_num(needed_new: usize, used_nums: &BTreeSet<usize>) -> usize {
    let mut cursor = 1usize;
    let mut max_num = 0usize;
    for _ in 0..needed_new {
        while used_nums.contains(&cursor) {
            cursor += 1;
        }
        max_num = cursor;
        cursor += 1;
    }
    max_num
}

fn is_extension_like_term(term: &str) -> bool {
    let t = term.trim().to_ascii_lowercase();
    if t.starts_with('.') {
        return true;
    }
    matches!(
        t.as_str(),
        "pdf"
            | "doc"
            | "docx"
            | "hwp"
            | "hwpx"
            | "xls"
            | "xlsx"
            | "csv"
            | "ppt"
            | "pptx"
            | "txt"
            | "md"
            | "markdown"
            | "png"
            | "jpg"
            | "jpeg"
            | "gif"
            | "bmp"
            | "webp"
            | "svg"
            | "heic"
            | "heif"
            | "tif"
            | "tiff"
            | "mp4"
            | "mov"
            | "avi"
            | "mkv"
            | "mp3"
            | "wav"
            | "zip"
            | "7z"
            | "rar"
            | "tar"
            | "gz"
            | "exe"
            | "msi"
            | "json"
            | "yaml"
            | "yml"
            | "xml"
            | "html"
            | "htm"
    )
}
