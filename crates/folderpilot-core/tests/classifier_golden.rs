//! Golden corpus, determinism, guard, and persistence tests for the local classifier.

use folderpilot_core::{
    cancel::CancelToken,
    classifier::{
        AiClassifierProvider, ClassificationConfig, NullAiProvider, SeedTaxonomy, classify_items,
    },
    config::{MoveUnitMode, RerunMode},
    events::NoopProgressSink,
    extractor::ExtractionStatus,
    models::{
        ClassificationInput, ConfidenceTier, EntryType, FileAttributes, MoveUnitRole, ScanStatus,
        ScannedItem,
    },
    models::{ScanSession, ScanSessionStatus},
    scanner::ScanOutput,
    storage::{ClassificationRepository, Database, ScanRepository},
};

fn make_input(
    id: &str,
    name: &str,
    ext: Option<&str>,
    title: Option<&str>,
    content: Option<&str>,
    extraction_status: ExtractionStatus,
) -> ClassificationInput {
    ClassificationInput {
        item: ScannedItem {
            id: id.to_string(),
            session_id: "sc_golden".to_string(),
            parent_item_id: None,
            relative_path: name.to_string(),
            absolute_path: format!(r"C:\Temp\{name}"),
            name: name.to_string(),
            extension: ext.map(str::to_string),
            entry_type: EntryType::File,
            move_unit_role: MoveUnitRole::MoveTarget,
            size_bytes: 1024,
            depth: 1,
            created_at: None,
            modified_at: None,
            attributes: FileAttributes::default(),
            file_id: None,
            scan_status: ScanStatus::Ok,
            extraction_status: extraction_status.as_db_str().to_string(),
            note: None,
        },
        title: title.map(str::to_string),
        content_text: content.map(str::to_string),
        extraction_status,
    }
}

fn golden_corpus() -> Vec<ClassificationInput> {
    vec![
        make_input(
            "f1",
            "linux_driver.c",
            Some("c"),
            None,
            Some("#include <linux/module.h> kernel driver devicetree gpio"),
            ExtractionStatus::Ok,
        ),
        make_input(
            "f2",
            "linux_driver.h",
            Some("h"),
            None,
            Some("linux kernel driver interface gpio"),
            ExtractionStatus::Ok,
        ),
        make_input(
            "f3",
            "report.pdf",
            Some("pdf"),
            Some("Quarterly Report"),
            Some("quarterly summary analysis review"),
            ExtractionStatus::Ok,
        ),
        make_input(
            "f4",
            "report_backup.pdf",
            Some("pdf"),
            Some("Quarterly Report"),
            Some("quarterly summary analysis"),
            ExtractionStatus::Ok,
        ),
        make_input(
            "f5",
            "임베디드_리눅스_회의록.md",
            Some("md"),
            Some("임베디드 리눅스 회의록"),
            Some("오늘 회의 안건 커널 빌드"),
            ExtractionStatus::Ok,
        ),
        make_input(
            "f6",
            "apollo_telemetry.pdf",
            Some("pdf"),
            None,
            Some("orbital propulsion burn schedule"),
            ExtractionStatus::Ok,
        ),
        make_input(
            "f7",
            "apollo_telemetry_backup.pdf",
            Some("pdf"),
            None,
            Some("orbital propulsion burn schedule"),
            ExtractionStatus::Ok,
        ),
        make_input(
            "f8",
            "unknown_file.dat",
            Some("dat"),
            None,
            None,
            ExtractionStatus::Unsupported,
        ),
        // Guard test: `.c` extension alone with unrelated content must NOT match Embedded Linux.
        make_input(
            "f9",
            "hello.c",
            Some("c"),
            None,
            Some("printf hello world"),
            ExtractionStatus::Ok,
        ),
    ]
}

#[test]
fn golden_corpus_classifies_accurately_and_explains_evidence()
-> Result<(), Box<dyn std::error::Error>> {
    let taxonomy = SeedTaxonomy::load_default()?;
    let config = ClassificationConfig::default();
    let inputs = golden_corpus();

    let results = classify_items(
        "job_golden",
        "sc_golden",
        &inputs,
        &config,
        &taxonomy,
        &CancelToken::new(),
        &NoopProgressSink,
    );

    let find = |id: &str| results.iter().find(|r| r.file_meta_id == id);

    let f1 = find("f1").ok_or("missing f1")?;
    let f2 = find("f2").ok_or("missing f2")?;
    assert_eq!(f1.topic_key.as_deref(), Some("embedded_linux"));
    assert_eq!(f2.topic_key.as_deref(), Some("embedded_linux"));
    assert_eq!(f1.confidence_tier, ConfidenceTier::High);
    assert!(!f1.evidence.matched_keywords.is_empty());

    let f3 = find("f3").ok_or("missing f3")?;
    let f4 = find("f4").ok_or("missing f4")?;
    assert_eq!(f3.topic_key.as_deref(), Some("reports_proposals"));
    assert_eq!(f4.topic_key.as_deref(), Some("reports_proposals"));

    // Same-stem unknown domain pair clusters together cleanly.
    let f6 = find("f6").ok_or("missing f6")?;
    let f7 = find("f7").ok_or("missing f7")?;
    assert!(f6.topic_key.is_some());
    assert_eq!(f6.topic_key, f7.topic_key);
    assert!(!f6.evidence.similar_items.is_empty());

    // Unknown file stays unclassified.
    let f8 = find("f8").ok_or("missing f8")?;
    assert_eq!(f8.confidence_tier, ConfidenceTier::Unclassified);
    assert!(f8.topic_key.is_none());

    // `.c` extension alone must not trigger Embedded Linux.
    let f9 = find("f9").ok_or("missing f9")?;
    assert_ne!(f9.topic_key.as_deref(), Some("embedded_linux"));

    // AI provider default is strictly offline.
    assert!(!NullAiProvider.requires_network());
    Ok(())
}

#[test]
fn classification_is_100_percent_deterministic_and_persists()
-> Result<(), Box<dyn std::error::Error>> {
    let taxonomy = SeedTaxonomy::load_default()?;
    let config = ClassificationConfig::default();
    let inputs = golden_corpus();

    let baseline: Vec<_> = classify_items(
        "job_det",
        "sc_golden",
        &inputs,
        &config,
        &taxonomy,
        &CancelToken::new(),
        &NoopProgressSink,
    )
    .into_iter()
    .map(|r| (r.file_meta_id, r.topic_key, r.confidence_tier))
    .collect();

    for _ in 0..9 {
        let run: Vec<_> = classify_items(
            "job_det",
            "sc_golden",
            &inputs,
            &config,
            &taxonomy,
            &CancelToken::new(),
            &NoopProgressSink,
        )
        .into_iter()
        .map(|r| (r.file_meta_id, r.topic_key, r.confidence_tier))
        .collect();
        assert_eq!(run, baseline);
    }

    // Verify SQLite roundtrip.
    let db = Database::open_in_memory()?;
    let scan_output = ScanOutput {
        session: ScanSession {
            id: "sc_golden".to_string(),
            root_path: r"C:\Temp".to_string(),
            volume_id: None,
            move_unit_mode: MoveUnitMode::SmartUnit,
            rerun_mode: RerunMode::Incremental,
            status: ScanSessionStatus::Completed,
            total_files: inputs.len() as u64,
            total_dirs: 0,
            total_bytes: 0,
            warning_count: 0,
            error_count: 0,
            started_at: "2026-12-20T00:00:00Z".to_string(),
            completed_at: Some("2026-12-20T00:00:01Z".to_string()),
        },
        items: inputs.iter().map(|i| i.item.clone()).collect(),
        warnings: Vec::new(),
    };
    ScanRepository::new(&db).save_scan_output(&scan_output)?;

    let full_results = classify_items(
        "job_db",
        "sc_golden",
        &inputs,
        &config,
        &taxonomy,
        &CancelToken::new(),
        &NoopProgressSink,
    );
    let repo = ClassificationRepository::new(&db);
    repo.save_results("sc_golden", &full_results)?;
    let reloaded = repo.load_by_session("sc_golden")?;
    assert_eq!(reloaded.len(), full_results.len());
    Ok(())
}

#[test]
fn preserves_organized_resume_subfolders_and_groups_same_purpose_together()
-> Result<(), Box<dyn std::error::Error>> {
    use folderpilot_core::{
        classifier::summarize_atomic_folder, models::PlanningOptions, models::ScanOptions,
        organizer::build_organization_plan, platform::LocalFileSystem, scanner::scan_directory,
    };

    let temp = tempfile::tempdir()?;
    let root = temp.path();

    // Organized parent folder containing company-specific subfolders (must stay intact!).
    std::fs::create_dir_all(root.join("이력서/삼성"))?;
    std::fs::create_dir_all(root.join("이력서/현대"))?;
    std::fs::write(
        root.join("이력서/삼성/홍길동_이력서.txt"),
        "삼성전자 지원 이력서",
    )?;
    std::fs::write(
        root.join("이력서/현대/홍길동_자소서.txt"),
        "현대자동차 자기소개서",
    )?;

    // Loose file sharing the same purpose (careers/resumes).
    std::fs::write(root.join("경력기술서_최종.txt"), "경력기술서 및 포트폴리오")?;

    // Generic dump folder must still be flattened.
    std::fs::create_dir_all(root.join("Downloads"))?;
    std::fs::write(
        root.join("Downloads/카카오_자기소개서.txt"),
        "카카오 입사지원",
    )?;

    let scan = scan_directory(
        "job_resume",
        root,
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

    // `이력서` must be kept as ONE AtomicFolder (company subfolders untouched inside).
    let resume_dir = scan
        .items
        .iter()
        .find(|i| i.relative_path == "이력서")
        .ok_or("missing 이력서 folder")?;
    assert_eq!(resume_dir.move_unit_role, MoveUnitRole::AtomicFolder);
    assert!(
        scan.items
            .iter()
            .all(|i| !i.relative_path.starts_with("이력서/삼성"))
    );

    // `Downloads` must still be flattened.
    let dl_file = scan
        .items
        .iter()
        .find(|i| i.relative_path == "Downloads/카카오_자기소개서.txt")
        .ok_or("missing flattened Downloads file")?;
    assert_eq!(dl_file.move_unit_role, MoveUnitRole::MoveTarget);

    // Classify with Korean labels + atomic folder child summary.
    let inputs: Vec<ClassificationInput> = scan
        .items
        .iter()
        .filter(|i| {
            matches!(
                i.move_unit_role,
                MoveUnitRole::MoveTarget | MoveUnitRole::AtomicFolder
            )
        })
        .map(|item| ClassificationInput {
            item: item.clone(),
            title: None,
            content_text: if item.entry_type == EntryType::Dir {
                Some(summarize_atomic_folder(std::path::Path::new(
                    &item.absolute_path,
                )))
            } else {
                std::fs::read_to_string(&item.absolute_path).ok()
            },
            extraction_status: if item.entry_type == EntryType::Dir {
                ExtractionStatus::Unsupported
            } else {
                ExtractionStatus::Ok
            },
        })
        .collect();

    let taxonomy = SeedTaxonomy::load_default()?;
    let config = ClassificationConfig {
        prefer_korean_labels: true,
        ..Default::default()
    };
    let classes = classify_items(
        "job_cls_resume",
        &scan.session.id,
        &inputs,
        &config,
        &taxonomy,
        &CancelToken::new(),
        &NoopProgressSink,
    );

    // ALL 3 items (이력서/, 경력기술서_최종.txt, 카카오_자기소개서.txt) MUST share `careers_resumes`!
    assert_eq!(classes.len(), 3);
    for c in &classes {
        assert_eq!(
            c.topic_key.as_deref(),
            Some("careers_resumes"),
            "expected careers_resumes, got {:?} for {}",
            c.topic_key,
            c.file_meta_id
        );
    }

    // Plan produces ONE single folder: `01. Text/이력서 및 경력` with all 3 items (atomic dir + 2 .txt files).
    let plan = build_organization_plan(
        &scan.session.id,
        &scan.session.root_path,
        &scan.items,
        &classes,
        &[],
        &PlanningOptions::default(),
    );
    assert_eq!(plan.topic_count, 1);
    assert_eq!(plan.resources_count, 0);
    assert_eq!(plan.groups[0].folder_name, "01. Text/이력서 및 경력");
    assert_eq!(plan.groups[0].item_count, 3);
    Ok(())
}

#[test]
fn offline_compound_korean_and_everyday_topics_match_accurately()
-> Result<(), Box<dyn std::error::Error>> {
    let taxonomy = SeedTaxonomy::load_default()?;
    let config = ClassificationConfig {
        prefer_korean_labels: true,
        ..Default::default()
    };

    let mut nested_resume = make_input(
        "k3",
        "홍길동.pdf",
        Some("pdf"),
        None,
        None,
        ExtractionStatus::Unsupported,
    );
    nested_resume.item.relative_path = "이력서/삼성/홍길동.pdf".to_string();

    let inputs = vec![
        // Compound Korean nouns without underscores or spaces
        make_input(
            "k1",
            "삼성전자입사지원서.pdf",
            Some("pdf"),
            None,
            None,
            ExtractionStatus::Unsupported,
        ),
        make_input(
            "k2",
            "카카오자기소개서.docx",
            Some("docx"),
            None,
            None,
            ExtractionStatus::Unsupported,
        ),
        nested_resume,
        // Real estate / health
        make_input(
            "h1",
            "2026건강검진결과표.pdf",
            Some("pdf"),
            None,
            None,
            ExtractionStatus::Unsupported,
        ),
        make_input(
            "h2",
            "진단서사본.pdf",
            Some("pdf"),
            None,
            None,
            ExtractionStatus::Unsupported,
        ),
        make_input(
            "r1",
            "월세임대차계약서.pdf",
            Some("pdf"),
            None,
            None,
            ExtractionStatus::Unsupported,
        ),
        // Unambiguous media, installer, archive fallbacks
        make_input(
            "m1",
            "IMG_20260101_1234.jpg",
            Some("jpg"),
            None,
            None,
            ExtractionStatus::Unsupported,
        ),
        make_input(
            "m2",
            "KakaoTalk_20260101.png",
            Some("png"),
            None,
            None,
            ExtractionStatus::Unsupported,
        ),
        make_input(
            "s1",
            "ChromeSetup.exe",
            Some("exe"),
            None,
            None,
            ExtractionStatus::Unsupported,
        ),
        make_input(
            "s2",
            "tool.msi",
            Some("msi"),
            None,
            None,
            ExtractionStatus::Unsupported,
        ),
        make_input(
            "a1",
            "photos.zip",
            Some("zip"),
            None,
            None,
            ExtractionStatus::Unsupported,
        ),
        make_input(
            "a2",
            "dump.7z",
            Some("7z"),
            None,
            None,
            ExtractionStatus::Unsupported,
        ),
    ];

    let results = classify_items(
        "job_compound",
        "sc_compound",
        &inputs,
        &config,
        &taxonomy,
        &CancelToken::new(),
        &NoopProgressSink,
    );
    let find = |id: &str| {
        results
            .iter()
            .find(|r| r.file_meta_id == id)
            .and_then(|r| r.topic_key.as_deref())
    };

    assert_eq!(find("k1"), Some("careers_resumes"));
    assert_eq!(find("k2"), Some("careers_resumes"));
    assert_eq!(find("k3"), Some("careers_resumes"));
    assert_eq!(find("h1"), Some("personal_health"));
    assert_eq!(find("h2"), Some("personal_health"));
    assert_eq!(find("r1"), Some("real_estate_housing"));
    assert_eq!(find("m1"), Some("media_design"));
    assert_eq!(find("m2"), Some("media_design"));
    assert_eq!(find("s1"), Some("software_installers"));
    assert_eq!(find("s2"), Some("software_installers"));
    assert_eq!(find("a1"), Some("archives_backups"));
    assert_eq!(find("a2"), Some("archives_backups"));
    Ok(())
}

#[test]
fn organizes_itcs_layout_as_resources_pdf_markdown_with_min_two_subfolders()
-> Result<(), Box<dyn std::error::Error>> {
    use folderpilot_core::{
        models::{PlanningOptions, ScanOptions},
        organizer::build_organization_plan,
        platform::LocalFileSystem,
        scanner::scan_directory,
    };

    let temp = tempfile::tempdir()?;
    let root = temp.path();

    // Mirrors `D:\BackUp\2.Company\ITCS` with PDF/, PDF/00. MarkDown/, and scattered Downloads/.
    let pdf_dir = root.join("PDF");
    let md_dir = pdf_dir.join("00. MarkDown");
    let dl_dir = root.join("Downloads");
    std::fs::create_dir_all(&md_dir)?;
    std::fs::create_dir_all(&dl_dir)?;

    // PDF files: 3 IEEE, 2 KEPIC, 1 singleton IEC, 1 ungrouped manual
    std::fs::write(pdf_dir.join("IEEE Std 802.11.pdf"), "wifi")?;
    std::fs::write(pdf_dir.join("IEEE 1588-2019.pdf"), "ptp")?;
    std::fs::write(dl_dir.join("IEEE_485.pdf"), "battery")?;
    std::fs::write(pdf_dir.join("ENB 1100.pdf"), "kepic enb")?;
    std::fs::write(pdf_dir.join("END 2110.pdf"), "kepic end")?;
    std::fs::write(pdf_dir.join("IEC 61850.pdf"), "single iec")?;
    std::fs::write(pdf_dir.join("lonely_manual.pdf"), "single manual")?;

    // Markdown files inside `PDF/00. MarkDown`: 2 IEEE, 3 KEPIC, 1 ungrouped readme
    std::fs::write(md_dir.join("IEEE Std 802.11.md"), "wifi md")?;
    std::fs::write(md_dir.join("IEEE 1588-2019.md"), "ptp md")?;
    std::fs::write(md_dir.join("ENB 1100.md"), "kepic enb md")?;
    std::fs::write(md_dir.join("END 2110.md"), "kepic end md")?;
    std::fs::write(md_dir.join("ENE 3000.md"), "kepic ene md")?;
    std::fs::write(md_dir.join("readme_index.md"), "index md")?;

    let scan = scan_directory(
        "job_itcs",
        root,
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

    let inputs: Vec<ClassificationInput> = scan
        .items
        .iter()
        .filter(|i| {
            matches!(
                i.move_unit_role,
                MoveUnitRole::MoveTarget | MoveUnitRole::AtomicFolder
            )
        })
        .map(|item| ClassificationInput {
            item: item.clone(),
            title: None,
            content_text: std::fs::read_to_string(&item.absolute_path).ok(),
            extraction_status: ExtractionStatus::Ok,
        })
        .collect();

    let taxonomy = SeedTaxonomy::load_default()?;
    let classes = classify_items(
        "job_cls_itcs",
        &scan.session.id,
        &inputs,
        &ClassificationConfig::default(),
        &taxonomy,
        &CancelToken::new(),
        &NoopProgressSink,
    );

    let plan = build_organization_plan(
        &scan.session.id,
        &scan.session.root_path,
        &scan.items,
        &classes,
        &[],
        &PlanningOptions::default(),
    );

    let target_for = |src: &str| {
        plan.items
            .iter()
            .find(|i| i.source_rel_path == src)
            .map(|i| i.target_rel_path.as_str())
    };

    // 01. PDF subfolders (each >= 2 files)
    assert_eq!(
        target_for("PDF/IEEE Std 802.11.pdf"),
        Some("01. PDF/IEEE/IEEE Std 802.11.pdf")
    );
    assert_eq!(
        target_for("PDF/IEEE 1588-2019.pdf"),
        Some("01. PDF/IEEE/IEEE 1588-2019.pdf")
    );
    assert_eq!(
        target_for("Downloads/IEEE_485.pdf"),
        Some("01. PDF/IEEE/IEEE_485.pdf")
    );
    assert_eq!(
        target_for("PDF/ENB 1100.pdf"),
        Some("01. PDF/KEPIC/ENB 1100.pdf")
    );
    assert_eq!(
        target_for("PDF/END 2110.pdf"),
        Some("01. PDF/KEPIC/END 2110.pdf")
    );

    // 02. Markdown subfolders (each >= 2 files)
    assert_eq!(
        target_for("PDF/00. MarkDown/IEEE Std 802.11.md"),
        Some("02. Markdown/IEEE/IEEE Std 802.11.md")
    );
    assert_eq!(
        target_for("PDF/00. MarkDown/IEEE 1588-2019.md"),
        Some("02. Markdown/IEEE/IEEE 1588-2019.md")
    );
    assert_eq!(
        target_for("PDF/00. MarkDown/ENB 1100.md"),
        Some("02. Markdown/KEPIC/ENB 1100.md")
    );
    assert_eq!(
        target_for("PDF/00. MarkDown/END 2110.md"),
        Some("02. Markdown/KEPIC/END 2110.md")
    );
    assert_eq!(
        target_for("PDF/00. MarkDown/ENE 3000.md"),
        Some("02. Markdown/KEPIC/ENE 3000.md")
    );

    // All singletons & ungrouped files MUST go to 00. Resources!
    assert_eq!(
        target_for("PDF/IEC 61850.pdf"),
        Some("00. Resources/IEC 61850.pdf")
    );
    assert_eq!(
        target_for("PDF/lonely_manual.pdf"),
        Some("00. Resources/lonely_manual.pdf")
    );
    assert_eq!(
        target_for("PDF/00. MarkDown/readme_index.md"),
        Some("00. Resources/readme_index.md")
    );
    assert_eq!(plan.resources_count, 3);
    Ok(())
}

#[test]
fn custom_rules_markdown_drives_prefix_topic_format_and_min_size()
-> Result<(), Box<dyn std::error::Error>> {
    use folderpilot_core::{
        classifier::{classify_items_with_rules, parse_rules_markdown},
        models::PlanningOptions,
        organizer::build_organization_plan,
    };

    let md = r#"
## 기본 정책
- group_by_format: true
- min_group_size: 2

## 형식명 접두사
- MYSTD, MS -> MyStd

## 주제 키워드
- 보안점검: 취약점, 펜테스트, pentest

## 확장자 형식 폴더
- CAD: dwg, dxf
"#;
    let rules = parse_rules_markdown(md);

    let inputs = vec![
        make_input(
            "c1",
            "MYSTD-001.dwg",
            Some("dwg"),
            None,
            None,
            ExtractionStatus::Unsupported,
        ),
        make_input(
            "c2",
            "MS_002.dxf",
            Some("dxf"),
            None,
            None,
            ExtractionStatus::Unsupported,
        ),
        make_input(
            "s1",
            "웹_취약점_진단.pdf",
            Some("pdf"),
            None,
            None,
            ExtractionStatus::Ok,
        ),
        make_input(
            "s2",
            "pentest_summary.pdf",
            Some("pdf"),
            None,
            None,
            ExtractionStatus::Ok,
        ),
        make_input(
            "u1",
            "single_other.dwg",
            Some("dwg"),
            None,
            None,
            ExtractionStatus::Unsupported,
        ),
    ];

    let taxonomy = SeedTaxonomy::load_default()?;
    let classes = classify_items_with_rules(
        "job_md",
        "sc_md",
        &inputs,
        &ClassificationConfig {
            prefer_korean_labels: true,
            ..Default::default()
        },
        &taxonomy,
        Some(&rules),
        &CancelToken::new(),
        &NoopProgressSink,
    );

    let items: Vec<ScannedItem> = inputs.iter().map(|i| i.item.clone()).collect();
    let plan = build_organization_plan(
        "sc_md",
        r"C:\Temp",
        &items,
        &classes,
        &[],
        &PlanningOptions {
            group_by_format: rules.group_by_format.unwrap_or(true),
            min_group_size: rules.min_group_size.unwrap_or(2),
            custom_format_rules: rules.format_rules.clone(),
            ..Default::default()
        },
    );

    let target_for = |src: &str| {
        plan.items
            .iter()
            .find(|i| i.source_rel_path == src)
            .map(|i| i.target_rel_path.as_str())
    };
    assert_eq!(
        target_for("MYSTD-001.dwg"),
        Some("01. CAD/MyStd/MYSTD-001.dwg")
    );
    assert_eq!(target_for("MS_002.dxf"), Some("01. CAD/MyStd/MS_002.dxf"));
    assert_eq!(
        target_for("웹_취약점_진단.pdf"),
        Some("02. PDF/보안점검/웹_취약점_진단.pdf")
    );
    assert_eq!(
        target_for("pentest_summary.pdf"),
        Some("02. PDF/보안점검/pentest_summary.pdf")
    );
    assert_eq!(
        target_for("single_other.dwg"),
        Some("00. Resources/single_other.dwg")
    );
    Ok(())
}

#[test]
fn applies_para_jd_pilot_rules_end_to_end() -> Result<(), Box<dyn std::error::Error>> {
    use folderpilot_core::{
        classifier::{classify_items_with_rules, parse_rules_markdown},
        models::{PlanOpType, PlanningOptions},
        organizer::build_organization_plan,
    };

    let md = include_str!("../../../rules/para_jd.md");
    let rules = parse_rules_markdown(md);

    let mut invoice = make_input(
        "p1",
        "영수증_12월.pdf",
        Some("pdf"),
        None,
        None,
        ExtractionStatus::Ok,
    );
    invoice.item.modified_at = Some("2026-12-05T09:00:00Z".to_string());

    let mut screenshot = make_input(
        "p2",
        "화면 캡처 2026-12-20.png",
        Some("png"),
        None,
        None,
        ExtractionStatus::Unsupported,
    );
    screenshot.item.modified_at = Some("2026-12-20T10:00:00Z".to_string());

    let inputs = vec![
        invoice,
        screenshot,
        make_input(
            "p3",
            "ChromeSetup.exe",
            Some("exe"),
            None,
            None,
            ExtractionStatus::Unsupported,
        ),
        make_input(
            "p4",
            "brand_ui.fig",
            Some("fig"),
            None,
            None,
            ExtractionStatus::Unsupported,
        ),
        make_input(
            "p5",
            "건강검진결과.pdf",
            Some("pdf"),
            None,
            Some("병원 검진 결과"),
            ExtractionStatus::Ok,
        ),
        make_input(
            "p6",
            "홍길동_이력서.pdf",
            Some("pdf"),
            None,
            Some("경력 및 자격증"),
            ExtractionStatus::Ok,
        ),
        make_input(
            "p7",
            "mystery_file.dat",
            Some("dat"),
            None,
            None,
            ExtractionStatus::Unsupported,
        ),
    ];

    let taxonomy = SeedTaxonomy::load_default()?;
    let classes = classify_items_with_rules(
        "job_para",
        "sc_para",
        &inputs,
        &ClassificationConfig {
            prefer_korean_labels: true,
            ..Default::default()
        },
        &taxonomy,
        Some(&rules),
        &CancelToken::new(),
        &NoopProgressSink,
    );

    let items: Vec<ScannedItem> = inputs.iter().map(|i| i.item.clone()).collect();
    let plan = build_organization_plan(
        "sc_para",
        r"C:\Temp",
        &items,
        &classes,
        &[],
        &PlanningOptions {
            group_by_format: rules.group_by_format.unwrap_or(false),
            min_group_size: rules.min_group_size.unwrap_or(1),
            custom_format_rules: rules.format_rules.clone(),
            fallback_folder: rules.fallback_folder.clone(),
            direct_taxonomy_mode: rules.direct_taxonomy_mode,
            ..Default::default()
        },
    );

    let target_for = |src: &str| {
        plan.items
            .iter()
            .find(|i| i.source_rel_path == src)
            .map(|i| i.target_rel_path.as_str())
    };

    assert_eq!(
        target_for("영수증_12월.pdf"),
        Some("20. Areas/21. Finance_Tax/2026/영수증_12월.pdf")
    );
    assert_eq!(
        target_for("화면 캡처 2026-12-20.png"),
        Some("30. Resources/34. Screenshots_Clips/2026-12/화면 캡처 2026-12-20.png")
    );
    assert_eq!(
        target_for("ChromeSetup.exe"),
        Some("00. Inbox/00.02. Installers_Temp/ChromeSetup.exe")
    );
    assert_eq!(
        target_for("brand_ui.fig"),
        Some("30. Resources/32. Design_Assets/brand_ui.fig")
    );
    assert_eq!(
        target_for("건강검진결과.pdf"),
        Some("20. Areas/22. Health_Medical/건강검진결과.pdf")
    );
    assert_eq!(
        target_for("홍길동_이력서.pdf"),
        Some("20. Areas/23. Career_Admin/홍길동_이력서.pdf")
    );
    assert_eq!(
        target_for("mystery_file.dat"),
        Some("00. Inbox/00.01. Needs_Review/mystery_file.dat")
    );
    assert!(plan.items.iter().any(|i| i.op_type == PlanOpType::CreateDir
        && i.target_rel_path == "00. Inbox/00.01. Needs_Review"));
    Ok(())
}

#[test]
fn pilot_rules_r02_exif_photo_routes_and_renames_on_disk() -> Result<(), Box<dyn std::error::Error>>
{
    use folderpilot_core::{
        classifier::{classify_items_with_rules, parse_rules_markdown},
        models::PlanningOptions,
        organizer::build_organization_plan,
    };

    // Build a valid minimal JPEG with APP1 EXIF DateTimeOriginal = "2026:07:14 15:32:09".
    let mut tiff = Vec::new();
    tiff.extend_from_slice(b"II");
    tiff.extend_from_slice(&0x002Au16.to_le_bytes());
    tiff.extend_from_slice(&8u32.to_le_bytes());
    tiff.extend_from_slice(&1u16.to_le_bytes());
    tiff.extend_from_slice(&0x8769u16.to_le_bytes());
    tiff.extend_from_slice(&4u16.to_le_bytes());
    tiff.extend_from_slice(&1u32.to_le_bytes());
    tiff.extend_from_slice(&26u32.to_le_bytes());
    tiff.extend_from_slice(&0u32.to_le_bytes());
    tiff.extend_from_slice(&1u16.to_le_bytes());
    tiff.extend_from_slice(&0x9003u16.to_le_bytes());
    tiff.extend_from_slice(&2u16.to_le_bytes());
    tiff.extend_from_slice(&20u32.to_le_bytes());
    tiff.extend_from_slice(&44u32.to_le_bytes());
    tiff.extend_from_slice(&0u32.to_le_bytes());
    tiff.extend_from_slice(b"2026:07:14 15:32:09\0");

    let mut app1 = b"Exif\0\0".to_vec();
    app1.extend_from_slice(&tiff);
    let mut jpeg = vec![0xFF, 0xD8, 0xFF, 0xE1];
    jpeg.extend_from_slice(&((app1.len() + 2) as u16).to_be_bytes());
    jpeg.extend_from_slice(&app1);
    jpeg.extend_from_slice(&[0xFF, 0xD9]);

    let temp = tempfile::tempdir()?;
    let photo_path = temp.path().join("IMG_0099.jpg");
    let no_exif_path = temp.path().join("plain.jpg");
    std::fs::write(&photo_path, &jpeg)?;
    std::fs::write(&no_exif_path, [0xFFu8, 0xD8, 0xFF, 0xD9])?;

    let mut photo = make_input(
        "ex1",
        "IMG_0099.jpg",
        Some("jpg"),
        None,
        None,
        ExtractionStatus::Unsupported,
    );
    photo.item.absolute_path = photo_path.display().to_string();

    let mut plain = make_input(
        "ex2",
        "plain.jpg",
        Some("jpg"),
        None,
        None,
        ExtractionStatus::Unsupported,
    );
    plain.item.absolute_path = no_exif_path.display().to_string();

    let md = include_str!("../../../rules/para_jd.md");
    let rules = parse_rules_markdown(md);
    let taxonomy = SeedTaxonomy::load_default()?;
    let inputs = vec![photo, plain];

    let classes = classify_items_with_rules(
        "job_exif",
        "sc_exif",
        &inputs,
        &ClassificationConfig::default(),
        &taxonomy,
        Some(&rules),
        &CancelToken::new(),
        &NoopProgressSink,
    );

    let items: Vec<ScannedItem> = inputs.iter().map(|i| i.item.clone()).collect();
    let plan = build_organization_plan(
        "sc_exif",
        &temp.path().display().to_string(),
        &items,
        &classes,
        &[],
        &PlanningOptions {
            group_by_format: rules.group_by_format.unwrap_or(false),
            min_group_size: rules.min_group_size.unwrap_or(1),
            fallback_folder: rules.fallback_folder.clone(),
            direct_taxonomy_mode: rules.direct_taxonomy_mode,
            ..Default::default()
        },
    );

    let target_for = |src: &str| {
        plan.items
            .iter()
            .find(|i| i.source_rel_path == src)
            .map(|i| i.target_rel_path.as_str())
    };
    assert_eq!(
        target_for("IMG_0099.jpg"),
        Some("20. Areas/24. Media_Personal/2026/07/2026-07-14_153209_IMG_0099.jpg")
    );
    assert_eq!(
        target_for("plain.jpg"),
        Some("00. Inbox/00.01. Needs_Review/plain.jpg")
    );
    Ok(())
}

#[test]
fn applies_office_rules_content_classification_with_year_end_to_end()
-> Result<(), Box<dyn std::error::Error>> {
    use folderpilot_core::{
        classifier::{classify_items_with_rules, parse_rules_markdown},
        models::PlanningOptions,
        organizer::build_organization_plan,
    };

    let md = include_str!("../../../rules/office_rules.md");
    let rules = parse_rules_markdown(md);

    // No topic keyword in filename, only in extracted content.
    let mut content_only_meeting = make_input(
        "o1",
        "doc_01.pdf",
        Some("pdf"),
        None,
        Some("주간 회의록 및 주요 안건 정리 내용입니다."),
        ExtractionStatus::Ok,
    );
    content_only_meeting.item.modified_at = Some("2025-05-10T09:00:00Z".to_string());

    // Filename keyword matches fast-path rule directly.
    let mut fast_path_report = make_input(
        "o2",
        "2026_월간_보고서.docx",
        Some("docx"),
        None,
        None,
        ExtractionStatus::Unsupported,
    );
    fast_path_report.item.modified_at = Some("2026-03-01T12:00:00Z".to_string());

    // Two unnumbered similar items cluster into an unnumbered topic label;
    // under 사무용_RULES.md they must route to `00. 받은파일/00.01. 검토필요`
    // and never collide on decimal `30.` (`30. Resources/99. Etc` vs `30. 계약_공문`).
    let mut contract = make_input(
        "o3",
        "용역_계약서.pdf",
        Some("pdf"),
        None,
        None,
        ExtractionStatus::Unsupported,
    );
    contract.item.modified_at = Some("2026-04-01T09:00:00Z".to_string());

    let unnumbered_a = make_input(
        "o4",
        "alpha_beta_notes_1.txt",
        Some("txt"),
        None,
        Some("special unique jargon phrase xylophone"),
        ExtractionStatus::Ok,
    );
    let unnumbered_b = make_input(
        "o5",
        "alpha_beta_notes_2.txt",
        Some("txt"),
        None,
        Some("special unique jargon phrase xylophone"),
        ExtractionStatus::Ok,
    );

    let mut resume = make_input(
        "o6",
        "홍길동_이력서.pdf",
        Some("pdf"),
        None,
        None,
        ExtractionStatus::Unsupported,
    );
    resume.item.modified_at = Some("2025-11-20T09:00:00Z".to_string());

    let mut portfolio = make_input(
        "o7",
        "포트폴리오_보고서.pptx",
        Some("pptx"),
        None,
        None,
        ExtractionStatus::Unsupported,
    );
    portfolio.item.modified_at = Some("2026-06-15T09:00:00Z".to_string());

    let inputs = vec![
        content_only_meeting,
        fast_path_report,
        contract,
        unnumbered_a,
        unnumbered_b,
        resume,
        portfolio,
    ];
    let taxonomy = SeedTaxonomy::load_default()?;
    let classes = classify_items_with_rules(
        "job_office",
        "sc_office",
        &inputs,
        &ClassificationConfig {
            prefer_korean_labels: true,
            ..Default::default()
        },
        &taxonomy,
        Some(&rules),
        &CancelToken::new(),
        &NoopProgressSink,
    );

    let items: Vec<ScannedItem> = inputs.iter().map(|i| i.item.clone()).collect();
    let plan = build_organization_plan(
        "sc_office",
        r"C:\Temp",
        &items,
        &classes,
        &[],
        &PlanningOptions {
            group_by_format: rules.group_by_format.unwrap_or(false),
            min_group_size: rules.min_group_size.unwrap_or(1),
            fallback_folder: rules.fallback_folder.clone(),
            unnumbered_fallback_folder: rules.unnumbered_fallback_folder.clone(),
            direct_taxonomy_mode: rules.direct_taxonomy_mode,
            ..Default::default()
        },
    );

    let target_for = |src: &str| {
        plan.items
            .iter()
            .find(|i| i.source_rel_path == src)
            .map(|i| i.target_rel_path.as_str())
    };
    assert_eq!(
        target_for("doc_01.pdf"),
        Some("10. 회의기록/2025/doc_01.pdf")
    );
    assert_eq!(
        target_for("2026_월간_보고서.docx"),
        Some("20. 보고서_기획/2026/2026_월간_보고서.docx")
    );
    assert_eq!(
        target_for("용역_계약서.pdf"),
        Some("30. 계약_공문/2026/용역_계약서.pdf")
    );
    assert_eq!(
        target_for("alpha_beta_notes_1.txt"),
        Some("00. 받은파일/00.01. 검토필요/alpha_beta_notes_1.txt")
    );
    assert_eq!(
        target_for("alpha_beta_notes_2.txt"),
        Some("00. 받은파일/00.01. 검토필요/alpha_beta_notes_2.txt")
    );
    assert_eq!(
        target_for("홍길동_이력서.pdf"),
        Some("55. 이력서/2025/홍길동_이력서.pdf")
    );
    assert_eq!(
        target_for("포트폴리오_보고서.pptx"),
        Some("55. 이력서/2026/포트폴리오_보고서.pptx")
    );
    assert!(
        !plan
            .items
            .iter()
            .any(|i| i.target_rel_path.starts_with("30. Resources/"))
    );
    Ok(())
}

#[test]
fn consolidates_recurring_korean_filename_keyword_with_subfolders()
-> Result<(), Box<dyn std::error::Error>> {
    use folderpilot_core::{
        classifier::classify_items_with_rules,
        models::PlanningOptions,
        organizer::build_organization_plan,
    };

    let mut f1 = make_input(
        "k1",
        "2025_영업팀_업무리스트_회의록.docx",
        Some("docx"),
        None,
        Some("회의 안건 내용"),
        ExtractionStatus::Ok,
    );
    f1.item.modified_at = Some("2025-04-10T00:00:00Z".to_string());

    let mut f2 = make_input(
        "k2",
        "2026_보안점검_업무리스트_보고서.pdf",
        Some("pdf"),
        None,
        Some("보안 점검 보고서 내용"),
        ExtractionStatus::Ok,
    );
    f2.item.modified_at = Some("2026-02-15T00:00:00Z".to_string());

    let mut f3 = make_input(
        "k3",
        "개발팀_업무리스트_v1.xlsx",
        Some("xlsx"),
        None,
        None,
        ExtractionStatus::Unsupported,
    );
    f3.item.modified_at = Some("2026-06-01T00:00:00Z".to_string());

    let mut f4 = make_input(
        "k4",
        "주간업무리스트.xlsx",
        Some("xlsx"),
        None,
        None,
        ExtractionStatus::Unsupported,
    );
    f4.item.modified_at = Some("2026-06-05T00:00:00Z".to_string());

    let inputs = vec![f1, f2, f3, f4];
    let taxonomy = SeedTaxonomy::load_default()?;
    let classes = classify_items_with_rules(
        "job_kw",
        "sc_kw",
        &inputs,
        &ClassificationConfig {
            prefer_korean_labels: true,
            ..Default::default()
        },
        &taxonomy,
        None,
        &CancelToken::new(),
        &NoopProgressSink,
    );

    let items: Vec<ScannedItem> = inputs.iter().map(|i| i.item.clone()).collect();
    let plan = build_organization_plan(
        "sc_kw",
        r"C:\Temp",
        &items,
        &classes,
        &[],
        &PlanningOptions {
            group_by_format: false,
            topic_subtopic_year_mode: true,
            min_group_size: 2,
            ..Default::default()
        },
    );

    // All 4 files MUST share the exact same top-level folder `01. 업무리스트/`
    // despite containing `회의록`, `보고서`, `보안점검`, `개발팀`, `주간`!
    let mut top_dirs = std::collections::BTreeSet::new();
    for item in &plan.items {
        if item.op_type == folderpilot_core::models::PlanOpType::MoveFile {
            let top = item.target_rel_path.split('/').next().unwrap_or("");
            top_dirs.insert(top.to_string());
            assert!(
                item.target_rel_path.starts_with("01. 업무리스트/"),
                "expected '01. 업무리스트/...' but got '{}'",
                item.target_rel_path
            );
        }
    }
    assert_eq!(top_dirs.len(), 1);
    Ok(())
}
