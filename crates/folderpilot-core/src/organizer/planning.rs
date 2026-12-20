//! Read-only organization planner generating single-hop move plans, deterministic
//! `plan_hash` values, and bottom-up `RemoveEmptyDir` proposals (ADR-01, ADR-03).

use crate::{
    models::{
        ClassificationResult, CollisionStrategy, EntryType, MoveUnitRole, OrganizationPlan,
        PlanItem, PlanOpType, PlanStatus, PlanningOptions, RESOURCES_TOPIC_KEY, ScannedItem,
        TopicGroupSummary, UserOverride,
    },
    organizer::{
        grouping::group_items,
        naming::{check_long_path, sanitize_windows_name},
    },
    scanner::{RESOURCES_FOLDER_NAME, is_managed_folder},
    utc_now_rfc3339,
};
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

/// Generates a read-only [`OrganizationPlan`] from scanned items and classification outcomes.
///
/// **Zero file system mutations occur during planning.**
#[must_use]
pub fn build_organization_plan(
    session_id: &str,
    root_path: &str,
    all_scan_items: &[ScannedItem],
    classifications: &[ClassificationResult],
    overrides: &[UserOverride],
    options: &PlanningOptions,
) -> OrganizationPlan {
    let plan_id = format!("pl_{}", Uuid::now_v7());
    let created_at = utc_now_rfc3339();

    // Filter strictly to eligible move units (`MoveTarget` files or `AtomicFolder` dirs).
    // Parent/child duplication is impossible because atomic folder children were excluded at scan time.
    let eligible: Vec<ScannedItem> = all_scan_items
        .iter()
        .filter(|i| {
            matches!(
                i.move_unit_role,
                MoveUnitRole::MoveTarget | MoveUnitRole::AtomicFolder
            )
        })
        .cloned()
        .collect();

    let item_by_id: BTreeMap<&str, &ScannedItem> =
        eligible.iter().map(|i| (i.id.as_str(), i)).collect();

    let grouped = group_items(&eligible, classifications, overrides, options);

    // Build group summary counts.
    let mut group_counts: BTreeMap<String, (String, u64, u64, bool)> = BTreeMap::new();
    for (topic_key, (folder_name, is_existing)) in &grouped.topic_folders {
        group_counts.insert(topic_key.clone(), (folder_name.clone(), 0, 0, *is_existing));
    }

    let fallback_folder_name = options
        .fallback_folder
        .as_deref()
        .map(|s| {
            crate::organizer::naming::enforce_johnny_decimal_path(
                s,
                crate::organizer::naming::UNNUMBERED_FALLBACK_FOLDER,
            )
        })
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| RESOURCES_FOLDER_NAME.to_string());

    let mut needs_resources_dir = false;
    let mut move_items: Vec<PlanItem> = Vec::new();
    let mut used_targets_lower: BTreeSet<String> = BTreeSet::new();
    let mut moved_source_paths: BTreeSet<String> = BTreeSet::new();
    let mut dirs_to_create: BTreeMap<String, (String, bool)> = BTreeMap::new(); // folder_name -> (topic_key, create)

    for assign in &grouped.assignments {
        let Some(src_item) = item_by_id.get(assign.file_meta_id.as_str()).copied() else {
            continue;
        };

        let is_resources = assign.topic_key == RESOURCES_TOPIC_KEY;
        let entry_summary = group_counts
            .entry(assign.topic_key.clone())
            .or_insert_with(|| {
                (
                    fallback_folder_name.clone(),
                    0,
                    0,
                    grouped.resources_exists && fallback_folder_name == RESOURCES_FOLDER_NAME,
                )
            });

        let safe_name = assign
            .suggested_filename
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(sanitize_windows_name)
            .unwrap_or_else(|| sanitize_windows_name(&src_item.name));
        let desired_target = format!("{}/{safe_name}", assign.folder_name);

        // Skip no-op moves where the item is already at its target path (e.g. staying inside `00. Resources/`
        // or preserved unprefixed file inside an in-place sub-grouped folder).
        if assign.enabled && src_item.relative_path.eq_ignore_ascii_case(&desired_target) {
            used_targets_lower.insert(desired_target.to_lowercase());
            continue;
        }

        if assign.enabled {
            entry_summary.1 += 1;
            if assign.warning_code.as_deref() == Some("MEDIUM_CONFIDENCE") {
                entry_summary.2 += 1;
            }
            if is_resources {
                needs_resources_dir = true;
            } else {
                let is_existing = grouped
                    .topic_folders
                    .get(&assign.topic_key)
                    .is_some_and(|(_, ex)| *ex);
                dirs_to_create
                    .entry(assign.folder_name.clone())
                    .or_insert_with(|| (assign.topic_key.clone(), !is_existing));
            }
        }

        let mut collision_strategy = CollisionStrategy::None;
        let mut warning_code = assign.warning_code.clone();
        let mut warning_message = assign.warning_message.clone();

        if assign.enabled {
            let target_key = desired_target.to_lowercase();
            if !used_targets_lower.insert(target_key) {
                collision_strategy = CollisionStrategy::AutoRename;
                if warning_code.is_none() {
                    warning_code = Some("NAME_COLLISION".to_string());
                    warning_message = Some(
                        "Multiple items share this target filename — safe auto-rename will be applied".to_string(),
                    );
                }
            }
            if let Some(long_warn) = check_long_path(root_path, &desired_target)
                && warning_code.is_none()
            {
                warning_code = Some("LONG_PATH".to_string());
                warning_message = Some(long_warn);
            }
            moved_source_paths.insert(src_item.relative_path.clone());
        }

        let op_type = if src_item.entry_type == EntryType::Dir {
            PlanOpType::MoveDir
        } else {
            PlanOpType::MoveFile
        };

        move_items.push(PlanItem {
            id: format!("pi_{}", Uuid::now_v7()),
            plan_id: plan_id.clone(),
            file_meta_id: Some(src_item.id.clone()),
            seq_order: 0,
            op_type,
            source_rel_path: src_item.relative_path.clone(),
            target_rel_path: desired_target,
            topic_folder: Some(assign.folder_name.clone()),
            confidence_tier: assign.confidence_tier,
            user_override: assign.user_override,
            enabled: assign.enabled,
            collision_strategy,
            warning_code,
            warning_message,
        });
    }

    // Build ordered item list: 1) CreateDir -> 2) MoveFile/MoveDir -> 3) RemoveEmptyDir (bottom-up).
    let mut final_items: Vec<PlanItem> = Vec::new();
    let mut seq: u32 = 1;

    let fallback_already_exists =
        grouped.resources_exists && fallback_folder_name == RESOURCES_FOLDER_NAME;
    if needs_resources_dir && !fallback_already_exists {
        final_items.push(PlanItem {
            id: format!("pi_{}", Uuid::now_v7()),
            plan_id: plan_id.clone(),
            file_meta_id: None,
            seq_order: seq,
            op_type: PlanOpType::CreateDir,
            source_rel_path: String::new(),
            target_rel_path: fallback_folder_name.clone(),
            topic_folder: Some(fallback_folder_name.clone()),
            confidence_tier: None,
            user_override: false,
            enabled: true,
            collision_strategy: CollisionStrategy::None,
            warning_code: None,
            warning_message: None,
        });
        seq += 1;
    }

    for (folder_name, (_, should_create)) in &dirs_to_create {
        if *should_create {
            final_items.push(PlanItem {
                id: format!("pi_{}", Uuid::now_v7()),
                plan_id: plan_id.clone(),
                file_meta_id: None,
                seq_order: seq,
                op_type: PlanOpType::CreateDir,
                source_rel_path: String::new(),
                target_rel_path: folder_name.clone(),
                topic_folder: Some(folder_name.clone()),
                confidence_tier: None,
                user_override: false,
                enabled: true,
                collision_strategy: CollisionStrategy::None,
                warning_code: None,
                warning_message: None,
            });
            seq += 1;
        }
    }

    for mut mv in move_items {
        mv.seq_order = seq;
        seq += 1;
        final_items.push(mv);
    }

    // ADR-03: propose deleting only directories that become completely empty due to planned moves
    // and will NOT contain any newly created in-place subfolders.
    let mut empty_dir_rm_count: u64 = 0;
    if options.remove_empty_dirs && !moved_source_paths.is_empty() {
        let created_dirs: BTreeSet<String> = dirs_to_create
            .iter()
            .filter_map(|(k, (_, should_create))| {
                if *should_create {
                    Some(k.clone())
                } else {
                    None
                }
            })
            .collect();
        let rm_dirs = detect_newly_empty_dirs(all_scan_items, &moved_source_paths, &created_dirs);
        for rel_dir in rm_dirs {
            empty_dir_rm_count += 1;
            final_items.push(PlanItem {
                id: format!("pi_{}", Uuid::now_v7()),
                plan_id: plan_id.clone(),
                file_meta_id: None,
                seq_order: seq,
                op_type: PlanOpType::RemoveEmptyDir,
                source_rel_path: rel_dir,
                target_rel_path: String::new(),
                topic_folder: None,
                confidence_tier: None,
                user_override: false,
                enabled: true,
                collision_strategy: CollisionStrategy::None,
                warning_code: Some("EMPTY_DIR_REMOVAL".to_string()),
                warning_message: Some(
                    "Directory will become empty after moves (recreated on Undo)".to_string(),
                ),
            });
            seq += 1;
        }
    }

    let mut groups: Vec<TopicGroupSummary> = group_counts
        .into_iter()
        .filter(|(_, (_, count, _, _))| *count > 0)
        .map(
            |(topic_key, (folder_name, item_count, medium_warning_count, is_existing_managed))| {
                TopicGroupSummary {
                    is_resources: topic_key == RESOURCES_TOPIC_KEY,
                    topic_key,
                    folder_name,
                    item_count,
                    medium_warning_count,
                    is_existing_managed,
                }
            },
        )
        .collect();
    groups.sort_by(|a, b| a.folder_name.cmp(&b.folder_name));

    let topic_count = groups.iter().filter(|g| !g.is_resources).count() as u64;
    let resources_count = groups
        .iter()
        .filter(|g| g.is_resources)
        .map(|g| g.item_count)
        .sum();
    let move_count = final_items
        .iter()
        .filter(|i| i.enabled && matches!(i.op_type, PlanOpType::MoveFile | PlanOpType::MoveDir))
        .count() as u64;
    let warning_count = final_items
        .iter()
        .filter(|i| i.enabled && i.warning_code.is_some())
        .count() as u64;

    let plan_hash = compute_plan_hash(session_id, root_path, &final_items);

    OrganizationPlan {
        id: plan_id,
        session_id: session_id.to_string(),
        root_path: root_path.to_string(),
        plan_hash,
        status: PlanStatus::Previewed,
        topic_count,
        move_count,
        resources_count,
        empty_dir_rm_count,
        warning_count,
        groups,
        items: final_items,
        created_at,
        approved_at: None,
    }
}

/// Computes a deterministic BLAKE3 hash over the canonical ordered operations in a plan.
#[must_use]
pub fn compute_plan_hash(session_id: &str, root_path: &str, items: &[PlanItem]) -> String {
    let mut hasher = blake3::Hasher::new();
    hasher.update(session_id.as_bytes());
    hasher.update(b"\0");
    hasher.update(root_path.as_bytes());
    hasher.update(b"\n");
    for item in items {
        let line = format!(
            "{}|{}|{}|{}|{}|{}\n",
            item.seq_order,
            item.op_type.as_db_str(),
            item.source_rel_path,
            item.target_rel_path,
            item.enabled,
            item.collision_strategy.as_db_str(),
        );
        hasher.update(line.as_bytes());
    }
    hasher.finalize().to_hex().to_string()
}

/// Detects `ContainerFlattened` directories that had at least one moved item inside them
/// and zero remaining unmoved entries (returned deepest-first for safe bottom-up deletion).
/// Directories that will receive newly created child subfolders are never removed.
fn detect_newly_empty_dirs(
    all_scan_items: &[ScannedItem],
    moved_source_paths: &BTreeSet<String>,
    created_dirs: &BTreeSet<String>,
) -> Vec<String> {
    let mut candidate_dirs: Vec<(&str, u32)> = all_scan_items
        .iter()
        .filter(|i| {
            i.entry_type == EntryType::Dir
                && i.move_unit_role == MoveUnitRole::ContainerFlattened
                && !is_managed_folder(i.name.as_str())
        })
        .map(|i| (i.relative_path.as_str(), i.depth))
        .collect();

    // Sort deepest-first so child directories planned for removal don't block parents.
    candidate_dirs.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));

    let mut removed: BTreeSet<String> = BTreeSet::new();
    let mut ordered_removed = Vec::new();

    for (dir_rel, _) in candidate_dirs {
        let prefix = format!("{dir_rel}/");
        // Never remove a directory if we are creating a child subfolder inside it (e.g. in-place prefix split).
        if created_dirs
            .iter()
            .any(|cd| cd.eq_ignore_ascii_case(dir_rel) || cd.starts_with(&prefix))
        {
            continue;
        }
        let mut had_any_child = false;
        let mut has_remaining_child = false;

        for item in all_scan_items {
            if !item.relative_path.starts_with(&prefix) {
                continue;
            }
            // Only direct children decide emptiness (since nested dirs are processed bottom-up first).
            let rest = &item.relative_path[prefix.len()..];
            if rest.contains('/') {
                continue;
            }
            had_any_child = true;
            let child_moved_or_removed = moved_source_paths.contains(&item.relative_path)
                || removed.contains(&item.relative_path);
            if !child_moved_or_removed {
                has_remaining_child = true;
                break;
            }
        }

        if had_any_child && !has_remaining_child {
            removed.insert(dir_rel.to_string());
            ordered_removed.push(dir_rel.to_string());
        }
    }

    ordered_removed
}
