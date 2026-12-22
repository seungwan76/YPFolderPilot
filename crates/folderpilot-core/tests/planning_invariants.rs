//! Integration tests verifying Phase 5 planning invariants (ADR-01, ADR-02, ADR-03, ADR-06).

use folderpilot_core::{
    cancel::CancelToken,
    config::{MediumDefaultAction, MoveUnitMode, RerunMode},
    events::NoopProgressSink,
    models::{
        ApprovedPlan, ClassificationEvidence, ClassificationResult, ClassifierSource,
        CollisionStrategy, ConfidenceTier, EntryType, FileAttributes, MoveUnitRole, PlanOpType,
        PlanStatus, PlanningOptions, ScanOptions, ScanSessionStatus, ScanStatus, ScannedItem,
        UserOverride,
    },
    organizer::build_organization_plan,
    platform::LocalFileSystem,
    scanner::scan_directory,
    storage::{Database, PlanRepository, ScanRepository},
};
use std::collections::BTreeSet;

fn make_file(id: &str, rel: &str, name: &str, depth: u32) -> ScannedItem {
    ScannedItem {
        id: id.to_string(),
        session_id: "sc_plan".to_string(),
        parent_item_id: None,
        relative_path: rel.to_string(),
        absolute_path: format!(r"C:\Root\{rel}"),
        name: name.to_string(),
        extension: name.rsplit_once('.').map(|(_, e)| e.to_lowercase()),
        entry_type: EntryType::File,
        move_unit_role: MoveUnitRole::MoveTarget,
        size_bytes: 100,
        depth,
        created_at: None,
        modified_at: None,
        attributes: FileAttributes::default(),
        file_id: None,
        scan_status: ScanStatus::Ok,
        extraction_status: "OK".to_string(),
        note: None,
    }
}

fn make_dir(id: &str, rel: &str, name: &str, depth: u32, role: MoveUnitRole) -> ScannedItem {
    ScannedItem {
        id: id.to_string(),
        session_id: "sc_plan".to_string(),
        parent_item_id: None,
        relative_path: rel.to_string(),
        absolute_path: format!(r"C:\Root\{rel}"),
        name: name.to_string(),
        extension: None,
        entry_type: EntryType::Dir,
        move_unit_role: role,
        size_bytes: 0,
        depth,
        created_at: None,
        modified_at: None,
        attributes: FileAttributes::default(),
        file_id: None,
        scan_status: ScanStatus::Ok,
        extraction_status: "SKIPPED".to_string(),
        note: None,
    }
}

fn make_class(
    file_id: &str,
    topic_key: Option<&str>,
    label: Option<&str>,
    score: f64,
    tier: ConfidenceTier,
) -> ClassificationResult {
    ClassificationResult {
        id: format!("cl_{file_id}"),
        session_id: "sc_plan".to_string(),
        file_meta_id: file_id.to_string(),
        topic_key: topic_key.map(str::to_string),
        topic_label: label.map(str::to_string),
        confidence_score: score,
        confidence_tier: tier,
        classifier_source: ClassifierSource::Taxonomy,
        evidence: ClassificationEvidence {
            source: ClassifierSource::Taxonomy,
            matched_keywords: Vec::new(),
            similar_items: Vec::new(),
            extraction_status: "OK".to_string(),
            decision_reason: "test".to_string(),
            suggested_filename: None,
        },
        classified_at: "2026-12-20T00:00:00Z".to_string(),
    }
}

#[test]
fn enforces_minimum_two_rule_medium_policies_and_overrides() {
    let items = vec![
        make_file("f1", "driver.c", "driver.c", 1),
        make_file("f2", "driver.h", "driver.h", 1),
        make_file("f3", "lonely_hw.pdf", "lonely_hw.pdf", 1),
        make_file("f4", "unknown.dat", "unknown.dat", 1),
    ];
    let classes = vec![
        make_class(
            "f1",
            Some("embedded"),
            Some("Embedded Linux"),
            0.90,
            ConfidenceTier::High,
        ),
        make_class(
            "f2",
            Some("embedded"),
            Some("Embedded Linux"),
            0.60,
            ConfidenceTier::Medium,
        ),
        make_class(
            "f3",
            Some("hardware"),
            Some("Hardware Design"),
            0.85,
            ConfidenceTier::High,
        ),
        make_class("f4", None, None, 0.0, ConfidenceTier::Unclassified),
    ];

    // Default (TopicWithWarning): Embedded Linux survives with 2 items (1 High + 1 Medium);
    // Hardware Design has only 1 item -> demoted to 00. Resources.
    let plan = build_organization_plan(
        "sc_plan",
        r"C:\Root",
        &items,
        &classes,
        &[],
        &PlanningOptions::default(),
    );
    assert_eq!(plan.topic_count, 1);
    assert_eq!(plan.resources_count, 2);
    assert!(
        plan.groups
            .iter()
            .any(|g| g.folder_name == "01. Code/Embedded Linux" && g.item_count == 2)
    );

    let f3_item = plan
        .items
        .iter()
        .find(|i| i.file_meta_id.as_deref() == Some("f3"));
    assert_eq!(
        f3_item.and_then(|i| i.warning_code.as_deref()),
        Some("SINGLETON_GROUP")
    );

    // Conservative mode (KeepInResources): Medium item moves to Resources -> Embedded Linux drops to 1 -> dissolved!
    let conservative = PlanningOptions {
        medium_default_action: MediumDefaultAction::KeepInResources,
        ..Default::default()
    };
    let plan_cons =
        build_organization_plan("sc_plan", r"C:\Root", &items, &classes, &[], &conservative);
    assert_eq!(plan_cons.topic_count, 0);
    assert_eq!(plan_cons.resources_count, 4);

    // Override disabling 1 item inside a 2-item group also dissolves that topic!
    let overrides = vec![UserOverride {
        file_meta_id: "f2".to_string(),
        enabled: Some(false),
        target_topic_key: None,
    }];
    let plan_ov = build_organization_plan(
        "sc_plan",
        r"C:\Root",
        &items,
        &classes,
        &overrides,
        &PlanningOptions::default(),
    );
    assert_eq!(plan_ov.topic_count, 0);
    assert_eq!(plan_ov.move_count, 3);
}

#[test]
fn detects_bottom_up_empty_dirs_collisions_and_incremental_reuse() {
    let mut protected_ini = make_file("p_ini", "keep_dir/desktop.ini", "desktop.ini", 2);
    protected_ini.move_unit_role = MoveUnitRole::Protected;

    let items = vec![
        make_dir(
            "d1",
            "empty_after",
            "empty_after",
            1,
            MoveUnitRole::ContainerFlattened,
        ),
        make_dir(
            "d2",
            "empty_after/sub",
            "sub",
            2,
            MoveUnitRole::ContainerFlattened,
        ),
        make_file("f1", "empty_after/sub/report.pdf", "report.pdf", 3),
        make_file("f2", "other/report.pdf", "report.pdf", 2),
        make_dir(
            "d3",
            "keep_dir",
            "keep_dir",
            1,
            MoveUnitRole::ContainerFlattened,
        ),
        make_file("f3", "keep_dir/report2.pdf", "report2.pdf", 2),
        protected_ini,
    ];
    let classes = vec![
        make_class(
            "f1",
            Some("reports"),
            Some("Reports"),
            0.85,
            ConfidenceTier::High,
        ),
        make_class(
            "f2",
            Some("reports"),
            Some("Reports"),
            0.85,
            ConfidenceTier::High,
        ),
        make_class(
            "f3",
            Some("reports"),
            Some("Reports"),
            0.85,
            ConfidenceTier::High,
        ),
    ];

    let opts = PlanningOptions {
        existing_managed_folders: vec!["00. Resources".to_string(), "01. Reports".to_string()],
        rerun_mode: RerunMode::Incremental,
        remove_empty_dirs: true,
        group_by_format: false,
        ..Default::default()
    };

    let plan = build_organization_plan("sc_plan", r"C:\Root", &items, &classes, &[], &opts);

    // Reuses existing `01. Reports` without issuing CreateDir for it.
    assert!(
        !plan
            .items
            .iter()
            .any(|i| i.op_type == PlanOpType::CreateDir && i.target_rel_path == "01. Reports")
    );

    // Intra-plan collision on `01. Reports/report.pdf` flagged AutoRename.
    let colliding = plan
        .items
        .iter()
        .filter(|i| {
            i.target_rel_path == "01. Reports/report.pdf"
                && i.collision_strategy == CollisionStrategy::AutoRename
        })
        .count();
    assert_eq!(colliding, 1);

    // Bottom-up empty dir removals: `empty_after/sub` before `empty_after`; `keep_dir` NOT removed!
    let removals: Vec<&str> = plan
        .items
        .iter()
        .filter(|i| i.op_type == PlanOpType::RemoveEmptyDir)
        .map(|i| i.source_rel_path.as_str())
        .collect();
    assert_eq!(removals, vec!["empty_after/sub", "empty_after"]);

    // Type-state approval gate rejects unconfirmed and wrong hash.
    assert!(ApprovedPlan::approve(plan.clone(), &plan.plan_hash, false).is_err());
    assert!(ApprovedPlan::approve(plan.clone(), "bad_hash", true).is_err());
    let approved = ApprovedPlan::approve(plan.clone(), &plan.plan_hash, true);
    assert!(approved.is_ok());
}

#[test]
fn planning_does_not_modify_filesystem_and_persists_to_sqlite()
-> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    std::fs::create_dir_all(temp.path().join("misc"))?;
    std::fs::write(temp.path().join("misc/a.txt"), b"alpha")?;
    std::fs::write(temp.path().join("misc/b.txt"), b"beta")?;

    let snapshot_before: BTreeSet<String> = walkdir::WalkDir::new(temp.path())
        .into_iter()
        .filter_map(Result::ok)
        .map(|e| e.path().display().to_string())
        .collect();

    let scan = scan_directory(
        "job_p",
        temp.path(),
        &ScanOptions {
            move_unit_mode: MoveUnitMode::SmartUnit,
            rerun_mode: RerunMode::Incremental,
            reclassify_resources_on_rerun: true,
            include_hidden: false,
            exclude_patterns: vec![],
        },
        &LocalFileSystem,
        &CancelToken::new(),
        &NoopProgressSink,
    )?;
    assert_eq!(scan.session.status, ScanSessionStatus::Completed);

    let plan = build_organization_plan(
        &scan.session.id,
        &scan.session.root_path,
        &scan.items,
        &[],
        &[],
        &PlanningOptions::default(),
    );

    let snapshot_after: BTreeSet<String> = walkdir::WalkDir::new(temp.path())
        .into_iter()
        .filter_map(Result::ok)
        .map(|e| e.path().display().to_string())
        .collect();
    assert_eq!(snapshot_before, snapshot_after);

    let db = Database::open_in_memory()?;
    ScanRepository::new(&db).save_scan_output(&scan)?;
    let repo = PlanRepository::new(&db);
    repo.save_plan(&plan)?;
    let loaded = repo.load_plan(&plan.id)?.ok_or("plan missing")?;
    assert_eq!(loaded.plan_hash, plan.plan_hash);
    assert_eq!(loaded.items.len(), plan.items.len());
    repo.update_status(&plan.id, PlanStatus::Approved, Some("2026-12-20T01:00:00Z"))?;
    let reloaded = repo
        .load_plan(&plan.id)?
        .ok_or("plan missing after update")?;
    assert_eq!(reloaded.status, PlanStatus::Approved);
    Ok(())
}

#[test]
fn manual_override_custom_folder_and_rename_preserve_single_item() {
    let items = vec![
        make_file("f1", "a.pdf", "a.pdf", 1),
        make_file("f2", "b.pdf", "b.pdf", 1),
        make_file("f3", "special.txt", "special.txt", 1),
    ];
    let classes = vec![
        make_class(
            "f1",
            Some("reports"),
            Some("Reports"),
            0.90,
            ConfidenceTier::High,
        ),
        make_class(
            "f2",
            Some("reports"),
            Some("Reports"),
            0.90,
            ConfidenceTier::High,
        ),
        make_class("f3", None, None, 0.0, ConfidenceTier::Unclassified),
    ];

    let mut topic_label_hints = std::collections::BTreeMap::new();
    topic_label_hints.insert("reports".to_string(), "분기 보고서".to_string());
    topic_label_hints.insert("custom_box".to_string(), "내 수동 폴더".to_string());

    let overrides = vec![UserOverride {
        file_meta_id: "f3".to_string(),
        enabled: Some(true),
        target_topic_key: Some("custom_box".to_string()),
    }];

    let opts = PlanningOptions {
        topic_label_hints,
        group_by_format: false,
        ..Default::default()
    };

    let plan =
        build_organization_plan("sc_manual", r"C:\Root", &items, &classes, &overrides, &opts);
    assert_eq!(plan.topic_count, 2);
    assert_eq!(plan.resources_count, 0);
    assert!(
        plan.groups
            .iter()
            .any(|g| g.folder_name == "01. 내 수동 폴더" && g.item_count == 1)
    );
    assert!(
        plan.groups
            .iter()
            .any(|g| g.folder_name == "02. 분기 보고서" && g.item_count == 2)
    );
}

#[test]
fn enforces_johnny_decimal_dot_format_and_routes_unnumbered_to_30_resources_99_etc() {
    let items = vec![
        make_file("j1", "a.pdf", "a.pdf", 1),
        make_file("j2", "b.pdf", "b.pdf", 1),
    ];
    let classes = vec![
        make_class(
            "j1",
            Some("direct::20_Areas/21_Finance_Tax"),
            Some("20_Areas/21_Finance_Tax"),
            0.95,
            ConfidenceTier::High,
        ),
        make_class(
            "j2",
            Some("ai_unnumbered"),
            Some("MiscNotes"),
            0.90,
            ConfidenceTier::High,
        ),
    ];
    let opts = PlanningOptions {
        group_by_format: false,
        min_group_size: 1,
        direct_taxonomy_mode: true,
        ..Default::default()
    };
    let plan = build_organization_plan("sc_jd", r"C:\Root", &items, &classes, &[], &opts);
    let target_for = |src: &str| {
        plan.items
            .iter()
            .find(|i| i.source_rel_path == src)
            .map(|i| i.target_rel_path.as_str())
    };
    assert_eq!(target_for("a.pdf"), Some("20. Areas/21. Finance_Tax/a.pdf"));
    assert_eq!(target_for("b.pdf"), Some("30. Resources/99. Etc/b.pdf"));
}

#[test]
fn organizes_into_three_level_topic_subtopic_year_hierarchy() {
    use folderpilot_core::models::KeywordMatch;

    let mut kepic = make_file("t1", "KEPIC_ENB_1100.pdf", "KEPIC_ENB_1100.pdf", 0);
    kepic.modified_at = Some("2025-04-01T00:00:00Z".to_string());
    let mut ieee = make_file("t2", "IEEE_603.md", "IEEE_603.md", 0);
    ieee.modified_at = Some("2026-08-10T00:00:00Z".to_string());

    let mut resume_a = make_file("t3", "hong_portfolio.pdf", "hong_portfolio.pdf", 0);
    resume_a.modified_at = Some("2025-11-01T00:00:00Z".to_string());
    let mut resume_b = make_file("t4", "kim_resume.docx", "kim_resume.docx", 0);
    resume_b.modified_at = Some("2026-01-20T00:00:00Z".to_string());

    let singleton = make_file("t5", "alone.txt", "alone.txt", 0);

    let mut c3 = make_class(
        "t3",
        Some("careers_resumes"),
        Some("이력서 및 경력"),
        0.92,
        ConfidenceTier::High,
    );
    c3.evidence.matched_keywords.push(KeywordMatch {
        term: "포트폴리오".to_string(),
        field: "filename".to_string(),
        contribution: 0.9,
    });
    let c4 = make_class(
        "t4",
        Some("careers_resumes"),
        Some("이력서 및 경력"),
        0.90,
        ConfidenceTier::High,
    );

    let items = vec![kepic, ieee, resume_a, resume_b, singleton];
    let classes = vec![
        make_class(
            "t1",
            Some("std_kepic"),
            Some("KEPIC"),
            0.90,
            ConfidenceTier::High,
        ),
        make_class(
            "t2",
            Some("std_ieee"),
            Some("IEEE"),
            0.90,
            ConfidenceTier::High,
        ),
        c3,
        c4,
        make_class(
            "t5",
            Some("solo_topic"),
            Some("단독주제"),
            0.85,
            ConfidenceTier::High,
        ),
    ];

    let opts = PlanningOptions {
        group_by_format: false,
        topic_subtopic_year_mode: true,
        min_group_size: 2,
        ..Default::default()
    };
    let plan = build_organization_plan("sc_tsy", r"C:\Root", &items, &classes, &[], &opts);
    let target_for = |src: &str| {
        plan.items
            .iter()
            .find(|i| i.source_rel_path == src)
            .map(|i| i.target_rel_path.as_str())
    };

    // Format-first folders (PDF/Markdown) must NOT appear; 3-level Topic/SubTopic/Year is used.
    assert_eq!(
        target_for("KEPIC_ENB_1100.pdf"),
        Some("01. 기술 및 규격/KEPIC/2025/KEPIC_ENB_1100.pdf")
    );
    assert_eq!(
        target_for("IEEE_603.md"),
        Some("01. 기술 및 규격/IEEE/2026/IEEE_603.md")
    );
    assert_eq!(
        target_for("hong_portfolio.pdf"),
        Some("02. 이력서 및 경력/포트폴리오/2025/hong_portfolio.pdf")
    );
    assert_eq!(
        target_for("kim_resume.docx"),
        Some("02. 이력서 및 경력/일반/2026/kim_resume.docx")
    );
    assert_eq!(target_for("alone.txt"), Some("00. Resources/alone.txt"));
}

#[test]
fn enforces_max_top_level_topics_cap() {
    let items = vec![
        make_file("m1", "a1.pdf", "a1.pdf", 0),
        make_file("m2", "a2.pdf", "a2.pdf", 0),
        make_file("m3", "a3.pdf", "a3.pdf", 0),
        make_file("m4", "b1.pdf", "b1.pdf", 0),
        make_file("m5", "b2.pdf", "b2.pdf", 0),
        make_file("m6", "c1.pdf", "c1.pdf", 0),
        make_file("m7", "c2.pdf", "c2.pdf", 0),
    ];
    let classes = vec![
        make_class("m1", Some("topic_a"), Some("Alpha"), 0.9, ConfidenceTier::High),
        make_class("m2", Some("topic_a"), Some("Alpha"), 0.9, ConfidenceTier::High),
        make_class("m3", Some("topic_a"), Some("Alpha"), 0.9, ConfidenceTier::High),
        make_class("m4", Some("topic_b"), Some("Beta"), 0.9, ConfidenceTier::High),
        make_class("m5", Some("topic_b"), Some("Beta"), 0.9, ConfidenceTier::High),
        make_class("m6", Some("topic_c"), Some("Gamma"), 0.9, ConfidenceTier::High),
        make_class("m7", Some("topic_c"), Some("Gamma"), 0.9, ConfidenceTier::High),
    ];

    let opts = PlanningOptions {
        group_by_format: false,
        topic_subtopic_year_mode: true,
        min_group_size: 2,
        max_top_level_topics: Some(2),
        ..Default::default()
    };
    let plan = build_organization_plan("sc_cap", r"C:\Root", &items, &classes, &[], &opts);

    // Alpha (3 items) and Beta (2 items, alphabetical tie-break before Gamma) survive;
    // Gamma (2 items) overflows and moves to 00. Resources with TOPIC_LIMIT_EXCEEDED warning.
    assert_eq!(plan.topic_count, 2);
    let gamma_item = plan.items.iter().find(|i| i.source_rel_path == "c1.pdf");
    assert_eq!(
        gamma_item.map(|i| i.target_rel_path.as_str()),
        Some("00. Resources/c1.pdf")
    );
    assert_eq!(
        gamma_item.and_then(|i| i.warning_code.as_deref()),
        Some("TOPIC_LIMIT_EXCEEDED")
    );
}

#[test]
fn gap_fills_numbering_despite_high_existing_folder_and_skips_extension_subtopics() {
    use folderpilot_core::models::KeywordMatch;

    let mut d1 = make_file("g1", "shot1.png", "shot1.png", 0);
    d1.modified_at = Some("2026-02-01T00:00:00Z".to_string());
    let mut d2 = make_file("g2", "shot2.png", "shot2.png", 0);
    d2.modified_at = Some("2026-02-02T00:00:00Z".to_string());

    let mut r1 = make_file("g3", "plan1.pdf", "plan1.pdf", 0);
    r1.modified_at = Some("2026-03-01T00:00:00Z".to_string());
    let mut r2 = make_file("g4", "plan2.pdf", "plan2.pdf", 0);
    r2.modified_at = Some("2026-03-02T00:00:00Z".to_string());

    let mut c1 = make_class(
        "g1",
        Some("design_media"),
        Some("디자인 및 미디어"),
        0.85,
        ConfidenceTier::High,
    );
    c1.evidence.matched_keywords.push(KeywordMatch {
        term: ".png".to_string(),
        field: "extension".to_string(),
        contribution: 0.9,
    });
    let mut c2 = make_class(
        "g2",
        Some("design_media"),
        Some("디자인 및 미디어"),
        0.85,
        ConfidenceTier::High,
    );
    c2.evidence.matched_keywords.push(KeywordMatch {
        term: "png".to_string(),
        field: "extension".to_string(),
        contribution: 0.9,
    });

    let items = vec![d1, d2, r1, r2];
    let classes = vec![
        c1,
        c2,
        make_class(
            "g3",
            Some("reports"),
            Some("보고서 및 기획"),
            0.9,
            ConfidenceTier::High,
        ),
        make_class(
            "g4",
            Some("reports"),
            Some("보고서 및 기획"),
            0.9,
            ConfidenceTier::High,
        ),
    ];

    let opts = PlanningOptions {
        group_by_format: false,
        topic_subtopic_year_mode: true,
        min_group_size: 2,
        existing_managed_folders: vec!["00. Resources".to_string(), "98. Archive".to_string()],
        ..Default::default()
    };
    let plan = build_organization_plan("sc_gap", r"C:\Root", &items, &classes, &[], &opts);
    let target_for = |src: &str| {
        plan.items
            .iter()
            .find(|i| i.source_rel_path == src)
            .map(|i| i.target_rel_path.as_str())
    };

    // Despite existing `98. Archive`, new folders MUST start at `01.`, `02.` (2-digit width),
    // and `.png` / `png` must NOT become the subtopic folder name.
    assert_eq!(
        target_for("shot1.png"),
        Some("01. 디자인 및 미디어/일반/2026/shot1.png")
    );
    assert_eq!(
        target_for("plan1.pdf"),
        Some("02. 보고서 및 기획/일반/2026/plan1.pdf")
    );
}

#[test]
fn option_c_inherits_parent_topic_and_subtopic_for_organized_subfolders() {
    let mut a = make_file("oc1", "프로젝트A/기획/a.pdf", "a.pdf", 2);
    a.modified_at = Some("2025-05-01T00:00:00Z".to_string());
    let mut b = make_file("oc2", "프로젝트A/설계/b.docx", "b.docx", 2);
    b.modified_at = Some("2026-08-12T00:00:00Z".to_string());
    let mut c = make_file("oc3", "Downloads/misc/c.pdf", "c.pdf", 2);
    c.modified_at = Some("2026-01-10T00:00:00Z".to_string());
    let mut d = make_file("oc4", "Downloads/other/d.pdf", "d.pdf", 2);
    d.modified_at = Some("2026-01-11T00:00:00Z".to_string());

    // Even though classifier gave a.pdf and b.docx DIFFERENT topics,
    // both live under organized non-generic `프로젝트A/<subDir>/...` so they must
    // stay grouped under the SAME `01. 프로젝트A/` parent folder.
    let items = vec![a, b, c, d];
    let classes = vec![
        make_class("oc1", Some("reports"), Some("보고서"), 0.9, ConfidenceTier::High),
        make_class("oc2", Some("design"), Some("설계도"), 0.9, ConfidenceTier::High),
        make_class("oc3", Some("finance"), Some("재무"), 0.9, ConfidenceTier::High),
        make_class("oc4", Some("finance"), Some("재무"), 0.9, ConfidenceTier::High),
    ];

    let opts = PlanningOptions {
        group_by_format: false,
        topic_subtopic_year_mode: true,
        min_group_size: 2,
        ..Default::default()
    };
    let plan = build_organization_plan("sc_oc", r"C:\Root", &items, &classes, &[], &opts);
    let target_for = |src: &str| {
        plan.items
            .iter()
            .find(|i| i.source_rel_path == src)
            .map(|i| i.target_rel_path.as_str())
    };

    assert_eq!(
        target_for("프로젝트A/기획/a.pdf"),
        Some("02. 프로젝트A/기획/2025/a.pdf")
    );
    assert_eq!(
        target_for("프로젝트A/설계/b.docx"),
        Some("02. 프로젝트A/설계/2026/b.docx")
    );
    // Generic dump folder (`Downloads`) is NOT inherited and classifies normally by topic.
    assert_eq!(
        target_for("Downloads/misc/c.pdf"),
        Some("01. 재무/일반/2026/c.pdf")
    );
}
