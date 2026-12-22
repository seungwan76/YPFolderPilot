//! Thin Tauri IPC commands for read-only content extraction, classification,
//! organization planning, and Preview override recalculation (Phase 6).
//!
//! **Zero file system mutations occur in any command in this module.**

use crate::{
    ai::GeminiAiProvider,
    dto::{
        AiDisabledDto, AnalysisRowDto, IpcError, JobCompletedDto, JobFailedDto,
        StartAnalysisResultDto,
    },
    events::{EVENT_AI_DISABLED, EVENT_JOB_COMPLETED, EVENT_JOB_FAILED, ThrottledTauriEmitter},
    state::AppState,
};
use folderpilot_core::{
    cancel::CancelToken,
    classifier::{
        AiClassificationContext, AiClassifierProvider, ClassificationConfig, SeedTaxonomy,
        classify_items_with_rules, load_rules_markdown_file, summarize_atomic_folder,
        tokenize_weighted,
    },
    config::LanguageMode,
    events::{JobPhase, ProgressEvent, ProgressSink},
    extractor::{ExtractionLimits, ExtractionStatus, extract_batch},
    models::{
        ClassificationInput, ClassifierSource, ConfidenceTier, MoveUnitRole, OrganizationPlan,
        PlanStatus, PlanningOptions, ScannedItem, UserOverride,
    },
    organizer::build_organization_plan,
    platform::LocalFileSystem,
    scanner::validate_root,
    storage::{
        ClassificationRepository, ExtractionRepository, PlanRepository, ScanRepository,
        SettingsRepository,
    },
};
use std::collections::BTreeMap;
use std::path::Path;
use tauri::{AppHandle, Emitter, Manager, State};
use tracing::{error, info, warn};
use uuid::Uuid;

/// Starts the full read-only pipeline: Extract -> Classify -> (Optional Consented AI) -> Plan.
#[tauri::command]
pub fn start_analysis(
    session_id: String,
    ai_consent_acknowledged: Option<bool>,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<StartAnalysisResultDto, IpcError> {
    let (session, all_items, settings) = {
        let db = state
            .db
            .lock()
            .map_err(|_| IpcError::internal("database mutex poisoned"))?;
        let scan_repo = ScanRepository::new(&db);
        let session = scan_repo
            .get_session(&session_id)
            .map_err(IpcError::from)?
            .ok_or_else(|| IpcError::internal("scan session not found"))?;
        let all_items = scan_repo
            .load_all_items(&session_id)
            .map_err(IpcError::from)?;
        let settings = SettingsRepository::new(&db)
            .load()
            .map_err(IpcError::from)?;
        (session, all_items, settings)
    };

    let job_id = format!("job_{}", Uuid::now_v7());
    let token = CancelToken::new();
    {
        let mut jobs = state
            .active_jobs
            .lock()
            .map_err(|_| IpcError::internal("active_jobs mutex poisoned"))?;
        jobs.insert(job_id.clone(), token.clone());
    }

    let app_handle = app.clone();
    let job_id_worker = job_id.clone();

    tauri::async_runtime::spawn(async move {
        let emitter = ThrottledTauriEmitter::new(app_handle.clone());
        let w_job_id = job_id_worker.clone();
        let w_token = token.clone();
        let w_session_id = session.id.clone();
        let w_root_path = session.root_path.clone();
        let w_app_handle = app_handle.clone();

        let join_res = tokio::task::spawn_blocking(move || -> Result<_, IpcError> {
            let taxonomy = SeedTaxonomy::load_default().map_err(IpcError::from)?;
            let limits = ExtractionLimits::default();

            // 1) Extract content for eligible MoveTarget files.
            let file_targets: Vec<ScannedItem> = all_items
                .iter()
                .filter(|i| i.move_unit_role == MoveUnitRole::MoveTarget)
                .cloned()
                .collect();

            let extracted = extract_batch(&w_job_id, &file_targets, &limits, &w_token, &emitter);
            if w_token.is_cancelled() {
                return Ok((None, Vec::new(), Vec::new(), true));
            }

            let extracted_by_id: BTreeMap<String, _> = extracted
                .iter()
                .map(|e| (e.file_meta_id.clone(), e.content.clone()))
                .collect();

            // 2) Build classification inputs (files + atomic project folders).
            let inputs: Vec<ClassificationInput> = all_items
                .iter()
                .filter(|i| {
                    matches!(
                        i.move_unit_role,
                        MoveUnitRole::MoveTarget | MoveUnitRole::AtomicFolder
                    )
                })
                .map(|item| {
                    if let Some(ext) = extracted_by_id.get(&item.id) {
                        ClassificationInput {
                            item: item.clone(),
                            title: ext.title.clone(),
                            content_text: if ext.text.is_empty() {
                                None
                            } else {
                                Some(ext.text.clone())
                            },
                            extraction_status: ext.status,
                        }
                    } else {
                        let folder_summary =
                            summarize_atomic_folder(Path::new(&item.absolute_path));
                        let combined = match &item.note {
                            Some(n) if !folder_summary.is_empty() => format!("{n} {folder_summary}"),
                            Some(n) => n.clone(),
                            None => folder_summary,
                        };
                        ClassificationInput {
                            item: item.clone(),
                            title: None,
                            content_text: if combined.is_empty() {
                                None
                            } else {
                                Some(combined)
                            },
                            extraction_status: ExtractionStatus::Unsupported,
                        }
                    }
                })
                .collect();

            // 2b) Load optional user-selected Markdown rules file.
            let (custom_rules_md_text, custom_rules) = match settings.rules_md_path.as_deref() {
                Some(raw_path) if !raw_path.trim().is_empty() => {
                    match load_rules_markdown_file(Path::new(raw_path.trim())) {
                        Ok((raw, parsed)) => {
                            info!(
                                path = raw_path,
                                prefixes = parsed.prefix_rules.len(),
                                topics = parsed.topic_rules.len(),
                                formats = parsed.format_rules.len(),
                                "loaded custom organization rules markdown"
                            );
                            (Some(raw), Some(parsed))
                        }
                        Err(err) => {
                            warn!(error = %err, path = raw_path, "failed to load custom rules markdown; continuing with built-in defaults");
                            (None, None)
                        }
                    }
                }
                _ => (None, None),
            };

            // 3) Local-first hybrid classification.
            let class_config = ClassificationConfig {
                thresholds: settings.classification_thresholds,
                similarity_threshold: 0.38,
                prefer_korean_labels: settings.ui_language == LanguageMode::KoKr,
                use_topic_modeling: true,
            };
            let mut classifications = classify_items_with_rules(
                &w_job_id,
                &w_session_id,
                &inputs,
                &class_config,
                &taxonomy,
                custom_rules.as_ref(),
                &w_token,
                &emitter,
            );
            if w_token.is_cancelled() {
                return Ok((None, Vec::new(), Vec::new(), true));
            }

            // 3b) Optional Phase 10 Gemini AI refinement (strictly gated on setting + explicit consent).
            if settings.ai_enabled && ai_consent_acknowledged.unwrap_or(false) {
                match GeminiAiProvider::from_env() {
                    Ok(Some(provider)) => {
                        let provider = provider.with_custom_rules_md(custom_rules_md_text.clone());
                        let input_by_id: BTreeMap<&str, &ClassificationInput> = inputs
                            .iter()
                            .map(|inp| (inp.item.id.as_str(), inp))
                            .collect();

                        // Privacy-minimal: only filenames + compact top tokens for non-High items.
                        let ai_contexts: Vec<AiClassificationContext> = classifications
                            .iter()
                            .filter(|c| c.confidence_tier != ConfidenceTier::High)
                            .filter_map(|c| {
                                let inp = input_by_id.get(c.file_meta_id.as_str())?;
                                let mut kw: Vec<(String, f64)> = inp
                                    .content_text
                                    .as_deref()
                                    .map(|txt| {
                                        let sample: String = txt.chars().take(1200).collect();
                                        tokenize_weighted(&sample).into_iter().collect()
                                    })
                                    .unwrap_or_default();
                                kw.sort_by(|a, b| b.1.total_cmp(&a.1));
                                let top_kw: Vec<String> =
                                    kw.into_iter().take(10).map(|(t, _)| t).collect();
                                Some(AiClassificationContext {
                                    file_meta_id: c.file_meta_id.clone(),
                                    name: inp.item.name.clone(),
                                    keywords: top_kw,
                                })
                            })
                            .collect();

                        if !ai_contexts.is_empty() {
                            emitter.on_progress(ProgressEvent {
                                job_id: w_job_id.clone(),
                                phase: JobPhase::Classifying,
                                current: 0,
                                total: 1,
                                percent: 92.0,
                                message: "Refining uncertain items with Gemini AI...".to_string(),
                                current_item: None,
                            });

                            match provider.classify_batch(&ai_contexts) {
                                Ok(hints) => {
                                    let hint_by_id: BTreeMap<&str, _> = hints
                                        .iter()
                                        .map(|h| (h.file_meta_id.as_str(), h))
                                        .collect();
                                    for c in &mut classifications {
                                        if let Some(hint) = hint_by_id.get(c.file_meta_id.as_str())
                                            && hint.confidence > c.confidence_score
                                        {
                                            c.topic_key = Some(hint.topic_key.clone());
                                            c.topic_label = Some(hint.topic_label.clone());
                                            c.confidence_score = hint.confidence;
                                            c.confidence_tier = if hint.confidence
                                                >= settings.classification_thresholds.high
                                            {
                                                ConfidenceTier::High
                                            } else if hint.confidence
                                                >= settings.classification_thresholds.medium
                                            {
                                                ConfidenceTier::Medium
                                            } else {
                                                ConfidenceTier::Low
                                            };
                                            c.classifier_source = ClassifierSource::AiOptional;
                                            c.evidence.source = ClassifierSource::AiOptional;
                                            c.evidence.decision_reason =
                                                "Refined by optional Gemini AI (user consented; filenames & keywords only)"
                                                    .to_string();
                                        }
                                    }
                                    info!(count = hints.len(), "applied Gemini AI hints");
                                }
                                Err(err) => {
                                    let reason = err.to_string();
                                    warn!(error = %reason, "Gemini AI call failed; auto-disabling AI and falling back to local classification");
                                    disable_ai_and_notify(&w_app_handle, &reason);
                                }
                            }
                        }
                    }
                    Ok(None) => {
                        let reason = "GEMINI_API_KEY is missing or still a placeholder".to_string();
                        warn!("{reason}; auto-disabling AI and using local engine");
                        disable_ai_and_notify(&w_app_handle, &reason);
                    }
                    Err(err) => {
                        let reason = err.to_string();
                        warn!(error = %reason, "could not initialize Gemini provider; auto-disabling AI and using local engine");
                        disable_ai_and_notify(&w_app_handle, &reason);
                    }
                }
            }

            // 4) Planning (Read-Only).
            emitter.on_progress(ProgressEvent {
                job_id: w_job_id.clone(),
                phase: JobPhase::Planning,
                current: 1,
                total: 2,
                percent: 50.0,
                message: "Generating organization plan...".to_string(),
                current_item: None,
            });

            let existing_managed_folders = validate_root(Path::new(&w_root_path), &LocalFileSystem)
                .map(|info| info.existing_managed_folders)
                .unwrap_or_default();

            let mut topic_label_hints = BTreeMap::new();
            for c in &classifications {
                if let (Some(k), Some(l)) = (&c.topic_key, &c.topic_label) {
                    topic_label_hints
                        .entry(k.clone())
                        .or_insert_with(|| l.clone());
                }
            }

            let direct_taxonomy_mode = custom_rules
                .as_ref()
                .is_some_and(|r| r.direct_taxonomy_mode);
            let group_by_format = custom_rules
                .as_ref()
                .and_then(|r| r.group_by_format)
                .unwrap_or(false);
            let plan_opts = PlanningOptions {
                medium_default_action: settings.medium_default_action,
                rerun_mode: settings.rerun_mode,
                remove_empty_dirs: settings.remove_empty_dirs,
                existing_managed_folders,
                topic_label_hints,
                group_by_format,
                min_group_size: custom_rules
                    .as_ref()
                    .and_then(|r| r.min_group_size)
                    .unwrap_or(2),
                custom_format_rules: custom_rules
                    .as_ref()
                    .map(|r| r.format_rules.clone())
                    .unwrap_or_default(),
                fallback_folder: custom_rules
                    .as_ref()
                    .and_then(|r| r.fallback_folder.clone()),
                unnumbered_fallback_folder: custom_rules
                    .as_ref()
                    .and_then(|r| r.unnumbered_fallback_folder.clone()),
                direct_taxonomy_mode,
                topic_subtopic_year_mode: !direct_taxonomy_mode && !group_by_format,
                max_top_level_topics: custom_rules
                    .as_ref()
                    .and_then(|r| r.max_top_level_topics)
                    .or(settings.max_top_level_topics),
            };

            let plan = build_organization_plan(
                &w_session_id,
                &w_root_path,
                &all_items,
                &classifications,
                &[],
                &plan_opts,
            );

            emitter.on_progress(ProgressEvent {
                job_id: w_job_id.clone(),
                phase: JobPhase::Planning,
                current: 2,
                total: 2,
                percent: 100.0,
                message: "Plan ready for preview".to_string(),
                current_item: None,
            });

            let extracted_pairs: Vec<_> = file_targets
                .into_iter()
                .zip(extracted)
                .map(|(s, e)| (s, e, None))
                .collect();

            Ok((Some(plan), extracted_pairs, classifications, false))
        })
        .await;

        cleanup_job(&app_handle, &job_id_worker);

        let result = match join_res {
            Ok(inner) => inner,
            Err(err) => {
                error!(error = %err, "analysis worker join error");
                let _ = app_handle.emit(
                    EVENT_JOB_FAILED,
                    &JobFailedDto {
                        job_id: job_id_worker,
                        error_code: "WORKER_JOIN_ERROR".to_string(),
                        message: err.to_string(),
                        recoverable: true,
                    },
                );
                return;
            }
        };

        match result {
            Ok((None, _, _, true)) => {
                let _ = app_handle.emit(
                    EVENT_JOB_COMPLETED,
                    &JobCompletedDto {
                        job_id: job_id_worker,
                        summary_id: None,
                        cancelled: true,
                        message: "Analysis cancelled".to_string(),
                    },
                );
            }
            Ok((Some(plan), extracted_pairs, classifications, false)) => {
                let plan_id = plan.id.clone();
                let summary_msg = format!(
                    "Planned {} topic(s), {} move(s), {} in 00. Resources",
                    plan.topic_count, plan.move_count, plan.resources_count
                );

                let save_res = app_handle
                    .try_state::<AppState>()
                    .ok_or_else(|| IpcError::internal("app state unavailable"))
                    .and_then(|st| {
                        let db = st
                            .db
                            .lock()
                            .map_err(|_| IpcError::internal("database mutex poisoned"))?;
                        ExtractionRepository::new(&db)
                            .save_batch(&extracted_pairs)
                            .map_err(IpcError::from)?;
                        ClassificationRepository::new(&db)
                            .save_results(&session.id, &classifications)
                            .map_err(IpcError::from)?;
                        PlanRepository::new(&db)
                            .save_plan(&plan)
                            .map_err(IpcError::from)?;
                        Ok(())
                    });

                match save_res {
                    Ok(()) => {
                        info!(%plan_id, "analysis and preview plan persisted");
                        let _ = app_handle.emit(
                            EVENT_JOB_COMPLETED,
                            &JobCompletedDto {
                                job_id: job_id_worker,
                                summary_id: Some(plan_id),
                                cancelled: false,
                                message: summary_msg,
                            },
                        );
                    }
                    Err(err) => {
                        error!(error = %err.message, "failed to persist analysis plan");
                        let _ = app_handle.emit(
                            EVENT_JOB_FAILED,
                            &JobFailedDto {
                                job_id: job_id_worker,
                                error_code: err.code,
                                message: err.message,
                                recoverable: err.recoverable,
                            },
                        );
                    }
                }
            }
            Ok(_) => {}
            Err(err) => {
                error!(code = %err.code, error = %err.message, "analysis failed");
                let _ = app_handle.emit(
                    EVENT_JOB_FAILED,
                    &JobFailedDto {
                        job_id: job_id_worker,
                        error_code: err.code,
                        message: err.message,
                        recoverable: err.recoverable,
                    },
                );
            }
        }
    });

    Ok(StartAnalysisResultDto { job_id })
}

/// Loads classification results joined with scan item metadata for `AnalysisPage`.
#[tauri::command]
pub fn get_analysis_results(
    session_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<AnalysisRowDto>, IpcError> {
    let db = state
        .db
        .lock()
        .map_err(|_| IpcError::internal("database mutex poisoned"))?;
    let scan_items = ScanRepository::new(&db)
        .load_all_items(&session_id)
        .map_err(IpcError::from)?;
    let classes = ClassificationRepository::new(&db)
        .load_by_session(&session_id)
        .map_err(IpcError::from)?;

    let item_by_id: BTreeMap<String, ScannedItem> =
        scan_items.into_iter().map(|i| (i.id.clone(), i)).collect();

    let mut rows = Vec::with_capacity(classes.len());
    for c in classes {
        if let Some(item) = item_by_id.get(&c.file_meta_id) {
            rows.push(AnalysisRowDto {
                file_meta_id: c.file_meta_id,
                relative_path: item.relative_path.clone(),
                name: item.name.clone(),
                move_unit_role: item.move_unit_role.as_db_str().to_string(),
                extraction_status: item.extraction_status.clone(),
                topic_key: c.topic_key,
                topic_label: c.topic_label,
                confidence_score: c.confidence_score,
                confidence_tier: c.confidence_tier.as_db_str().to_string(),
                classifier_source: c.classifier_source.as_db_str().to_string(),
                evidence: c.evidence,
            });
        }
    }

    rows.sort_by(|a, b| a.relative_path.cmp(&b.relative_path));
    Ok(rows)
}

/// Fetches a complete read-only organization plan for `PreviewPage`.
#[tauri::command]
pub fn get_plan_preview(
    plan_id: String,
    state: State<'_, AppState>,
) -> Result<Option<OrganizationPlan>, IpcError> {
    let db = state
        .db
        .lock()
        .map_err(|_| IpcError::internal("database mutex poisoned"))?;
    PlanRepository::new(&db)
        .load_plan(&plan_id)
        .map_err(IpcError::from)
}

/// Re-runs read-only grouping and planning after user overrides in Preview,
/// enforcing the minimum-2 rule dynamically and marking the old plan `SUPERSEDED`.
#[tauri::command]
pub fn update_plan_overrides(
    plan_id: String,
    overrides: Vec<UserOverride>,
    remove_empty_dirs: Option<bool>,
    topic_label_overrides: Option<BTreeMap<String, String>>,
    state: State<'_, AppState>,
) -> Result<OrganizationPlan, IpcError> {
    let db = state
        .db
        .lock()
        .map_err(|_| IpcError::internal("database mutex poisoned"))?;

    let plan_repo = PlanRepository::new(&db);
    let prev_plan = plan_repo
        .load_plan(&plan_id)
        .map_err(IpcError::from)?
        .ok_or_else(|| IpcError::internal("plan not found"))?;

    let all_items = ScanRepository::new(&db)
        .load_all_items(&prev_plan.session_id)
        .map_err(IpcError::from)?;
    let classifications = ClassificationRepository::new(&db)
        .load_by_session(&prev_plan.session_id)
        .map_err(IpcError::from)?;
    let settings = SettingsRepository::new(&db)
        .load()
        .map_err(IpcError::from)?;

    let existing_managed_folders = validate_root(Path::new(&prev_plan.root_path), &LocalFileSystem)
        .map(|info| info.existing_managed_folders)
        .unwrap_or_default();

    let mut topic_label_hints = BTreeMap::new();
    for c in &classifications {
        if let (Some(k), Some(l)) = (&c.topic_key, &c.topic_label) {
            topic_label_hints
                .entry(k.clone())
                .or_insert_with(|| l.clone());
        }
    }
    if let Some(custom_labels) = topic_label_overrides {
        for (k, v) in custom_labels {
            let trimmed = v.trim();
            if !k.trim().is_empty() && !trimmed.is_empty() {
                topic_label_hints.insert(k, trimmed.to_string());
            }
        }
    }

    let custom_rules = settings
        .rules_md_path
        .as_deref()
        .filter(|p| !p.trim().is_empty())
        .and_then(|p| load_rules_markdown_file(Path::new(p.trim())).ok())
        .map(|(_, parsed)| parsed);

    let direct_taxonomy_mode = custom_rules
        .as_ref()
        .is_some_and(|r| r.direct_taxonomy_mode);
    let group_by_format = custom_rules
        .as_ref()
        .and_then(|r| r.group_by_format)
        .unwrap_or(false);
    let options = PlanningOptions {
        medium_default_action: settings.medium_default_action,
        rerun_mode: settings.rerun_mode,
        remove_empty_dirs: remove_empty_dirs.unwrap_or(settings.remove_empty_dirs),
        existing_managed_folders,
        topic_label_hints,
        group_by_format,
        min_group_size: custom_rules
            .as_ref()
            .and_then(|r| r.min_group_size)
            .unwrap_or(2),
        custom_format_rules: custom_rules
            .as_ref()
            .map(|r| r.format_rules.clone())
            .unwrap_or_default(),
        fallback_folder: custom_rules
            .as_ref()
            .and_then(|r| r.fallback_folder.clone()),
        unnumbered_fallback_folder: custom_rules
            .as_ref()
            .and_then(|r| r.unnumbered_fallback_folder.clone()),
        direct_taxonomy_mode,
        topic_subtopic_year_mode: !direct_taxonomy_mode && !group_by_format,
        max_top_level_topics: custom_rules
            .as_ref()
            .and_then(|r| r.max_top_level_topics)
            .or(settings.max_top_level_topics),
    };

    let next_plan = build_organization_plan(
        &prev_plan.session_id,
        &prev_plan.root_path,
        &all_items,
        &classifications,
        &overrides,
        &options,
    );

    plan_repo
        .update_status(&plan_id, PlanStatus::Superseded, None)
        .map_err(IpcError::from)?;
    plan_repo.save_plan(&next_plan).map_err(IpcError::from)?;

    info!(prev_plan_id = %plan_id, new_plan_id = %next_plan.id, "recalculated plan with user overrides");
    Ok(next_plan)
}

fn cleanup_job(app: &AppHandle, job_id: &str) {
    if let Some(state) = app.try_state::<AppState>()
        && let Ok(mut jobs) = state.active_jobs.lock()
    {
        jobs.remove(job_id);
    }
}

fn disable_ai_and_notify(app: &AppHandle, reason: &str) {
    if let Some(state) = app.try_state::<AppState>()
        && let Ok(db) = state.db.lock()
    {
        let repo = SettingsRepository::new(&db);
        if let Ok(mut s) = repo.load() {
            s.ai_enabled = false;
            let _ = repo.save(&s);
        }
    }
    let _ = app.emit(
        EVENT_AI_DISABLED,
        &AiDisabledDto {
            reason: reason.to_string(),
        },
    );
}
