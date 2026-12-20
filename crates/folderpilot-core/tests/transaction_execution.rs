//! Phase 7 integration & fault-injection tests for safe file operations and NDJSON journaling.

use folderpilot_core::{
    cancel::CancelToken,
    config::{IntegrityMode, MoveUnitMode, RerunMode},
    error::CoreError,
    events::NoopProgressSink,
    models::{
        ApprovedPlan, ClassificationEvidence, ClassificationResult, ClassifierSource,
        ConfidenceTier, ExecutionOptions, PlanningOptions, ScanOptions, TransactionItemStatus,
        TransactionStatus, TransferMethod,
    },
    organizer::build_organization_plan,
    platform::{FileSystem, LocalFileSystem, OsEntryMetadata},
    scanner::scan_directory,
    storage::{Database, PlanRepository, ScanRepository, TransactionRepository},
    transaction::{execute_approved_plan, read_journal},
};
use std::{
    path::Path,
    sync::atomic::{AtomicUsize, Ordering},
};

fn build_scan_and_plan(
    root: &Path,
) -> Result<(folderpilot_core::scanner::ScanOutput, ApprovedPlan), Box<dyn std::error::Error>> {
    let scan = scan_directory(
        "job_s",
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

    let classes: Vec<ClassificationResult> = scan
        .items
        .iter()
        .filter(|i| i.name.starts_with("drv_"))
        .map(|i| ClassificationResult {
            id: format!("cl_{}", i.id),
            session_id: scan.session.id.clone(),
            file_meta_id: i.id.clone(),
            topic_key: Some("embedded_linux".to_string()),
            topic_label: Some("Embedded Linux".to_string()),
            confidence_score: 0.92,
            confidence_tier: ConfidenceTier::High,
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
        })
        .collect();

    let plan = build_organization_plan(
        &scan.session.id,
        &scan.session.root_path,
        &scan.items,
        &classes,
        &[],
        &PlanningOptions::default(),
    );
    let approved = ApprovedPlan::approve(plan.clone(), &plan.plan_hash, true)?;
    Ok((scan, approved))
}

#[test]
fn executes_normal_organize_collision_rename_empty_dir_and_journal()
-> Result<(), Box<dyn std::error::Error>> {
    let base = tempfile::tempdir()?;
    let root = base.path().join("root");
    let journals = base.path().join("journals");
    std::fs::create_dir_all(root.join("sub_old"))?;
    std::fs::write(root.join("sub_old/drv_a.c"), b"driver a")?;
    std::fs::write(root.join("drv_b.c"), b"driver b")?;
    // Existing collision file inside `00. Resources`
    std::fs::create_dir_all(root.join("00. Resources"))?;
    std::fs::write(root.join("00. Resources/existing.dat"), b"existing content")?;
    std::fs::write(root.join("existing.dat"), b"new incoming content")?;

    let (scan, approved) = build_scan_and_plan(&root)?;
    let opts = ExecutionOptions::new(journals.clone(), IntegrityMode::Paranoid);

    let out = execute_approved_plan(
        "job_exec",
        &approved,
        &opts,
        &LocalFileSystem,
        &CancelToken::new(),
        &NoopProgressSink,
    )?;

    assert_eq!(out.transaction.status, TransactionStatus::Completed);
    assert!(root.join("01. Code/Embedded Linux/drv_a.c").exists());
    assert!(root.join("01. Code/Embedded Linux/drv_b.c").exists());
    // Original `existing.dat` in `00. Resources` MUST remain intact, new one renamed to `(1)`.
    assert_eq!(
        std::fs::read(root.join("00. Resources/existing.dat"))?,
        b"existing content"
    );
    assert_eq!(
        std::fs::read(root.join("00. Resources/existing (1).dat"))?,
        b"new incoming content"
    );
    // Empty `sub_old` removed (ADR-03).
    assert!(!root.join("sub_old").exists());

    // External NDJSON journal is terminated cleanly.
    let parsed = read_journal(Path::new(&out.transaction.journal_path))?;
    assert!(!parsed.truncated_tail);
    assert!(parsed.is_terminated());

    // SQLite round-trip.
    let db = Database::open_in_memory()?;
    ScanRepository::new(&db).save_scan_output(&scan)?;
    PlanRepository::new(&db).save_plan(approved.plan())?;
    let tx_repo = TransactionRepository::new(&db);
    tx_repo.save_execution(&out)?;
    let loaded_tx = tx_repo
        .get_transaction(&out.transaction.id)?
        .ok_or("tx missing")?;
    assert_eq!(loaded_tx.status, TransactionStatus::Completed);
    assert_eq!(
        tx_repo.load_items(&out.transaction.id)?.len(),
        out.items.len()
    );
    Ok(())
}

#[test]
fn rejects_journal_inside_root_and_stale_plan() -> Result<(), Box<dyn std::error::Error>> {
    let base = tempfile::tempdir()?;
    let root = base.path().join("root");
    let journals = base.path().join("journals");
    std::fs::create_dir_all(&root)?;
    std::fs::write(root.join("sample.txt"), b"hello")?;

    let (_, approved) = build_scan_and_plan(&root)?;

    // Journal inside root must be rejected.
    let bad_opts = ExecutionOptions::new(root.join("journals"), IntegrityMode::Balanced);
    assert_eq!(
        execute_approved_plan(
            "job_bad",
            &approved,
            &bad_opts,
            &LocalFileSystem,
            &CancelToken::new(),
            &NoopProgressSink,
        )
        .err()
        .map(|e| e.code()),
        Some("INVALID_CONFIG")
    );

    // Delete source after planning -> PlanStale!
    std::fs::remove_file(root.join("sample.txt"))?;
    let ok_opts = ExecutionOptions::new(journals, IntegrityMode::Balanced);
    assert_eq!(
        execute_approved_plan(
            "job_stale",
            &approved,
            &ok_opts,
            &LocalFileSystem,
            &CancelToken::new(),
            &NoopProgressSink,
        )
        .err()
        .map(|e| e.code()),
        Some("PLAN_STALE")
    );
    Ok(())
}

/// Mock FS simulating cross-volume moves, optional copy corruption, disk full, and lock retries.
struct FaultMockFs {
    inner: LocalFileSystem,
    cross_volume: bool,
    corrupt_copy: bool,
    fake_free_bytes: Option<u64>,
    lock_failures_remaining: AtomicUsize,
}

impl FileSystem for FaultMockFs {
    fn symlink_metadata(&self, path: &Path) -> Result<OsEntryMetadata, CoreError> {
        let mut meta = self.inner.symlink_metadata(path)?;
        if self.cross_volume {
            meta.volume_id = Some(
                if path.to_string_lossy().contains("00. Resources")
                    || path.to_string_lossy().contains("01. ")
                {
                    "VOL_B".to_string()
                } else {
                    "VOL_A".to_string()
                },
            );
        }
        Ok(meta)
    }

    fn exists(&self, path: &Path) -> bool {
        self.inner.exists(path)
    }

    fn volume_id(&self, path: &Path) -> Option<String> {
        if self.cross_volume {
            let s = path.to_string_lossy();
            Some(if s.contains("00. Resources") || s.contains("01. ") {
                "VOL_B".to_string()
            } else {
                "VOL_A".to_string()
            })
        } else {
            self.inner.volume_id(path)
        }
    }

    fn free_space(&self, path: &Path) -> Option<u64> {
        self.fake_free_bytes.or_else(|| self.inner.free_space(path))
    }

    fn create_dir_all(&self, path: &Path) -> Result<(), CoreError> {
        self.inner.create_dir_all(path)
    }

    fn remove_empty_dir_strict(&self, path: &Path) -> Result<bool, CoreError> {
        self.inner.remove_empty_dir_strict(path)
    }

    fn rename_no_replace(&self, from: &Path, to: &Path) -> Result<(), CoreError> {
        if self.lock_failures_remaining.load(Ordering::SeqCst) > 0 {
            self.lock_failures_remaining.fetch_sub(1, Ordering::SeqCst);
            return Err(CoreError::FileLocked {
                path: from.to_path_buf(),
            });
        }
        self.inner.rename_no_replace(from, to)
    }

    fn copy_file_synced(&self, from: &Path, to: &Path) -> Result<(), CoreError> {
        self.inner.copy_file_synced(from, to)?;
        if self.corrupt_copy {
            std::fs::write(to, b"CORRUPTED_PAYLOAD").map_err(|source| CoreError::FileSystem {
                path: to.to_path_buf(),
                source,
            })?;
        }
        Ok(())
    }

    fn remove_file(&self, path: &Path) -> Result<(), CoreError> {
        self.inner.remove_file(path)
    }

    fn set_readonly(&self, path: &Path, readonly: bool) -> Result<(), CoreError> {
        self.inner.set_readonly(path, readonly)
    }

    fn hash_file(&self, path: &Path) -> Result<String, CoreError> {
        self.inner.hash_file(path)
    }
}

#[test]
fn mock_fs_cross_volume_hash_mismatch_disk_full_and_lock_retry()
-> Result<(), Box<dyn std::error::Error>> {
    // 1) Cross-volume success + BLAKE3 verification.
    let base1 = tempfile::tempdir()?;
    let root1 = base1.path().join("root");
    std::fs::create_dir_all(&root1)?;
    std::fs::write(root1.join("doc.txt"), b"important payload")?;
    let (_, approved1) = build_scan_and_plan(&root1)?;
    let mock_ok = FaultMockFs {
        inner: LocalFileSystem,
        cross_volume: true,
        corrupt_copy: false,
        fake_free_bytes: Some(1024 * 1024 * 1024),
        lock_failures_remaining: AtomicUsize::new(0),
    };
    let mut opts1 = ExecutionOptions::new(base1.path().join("journals"), IntegrityMode::Balanced);
    opts1.lock_retry_delays_ms = vec![0, 0];
    let res1 = execute_approved_plan(
        "j1",
        &approved1,
        &opts1,
        &mock_ok,
        &CancelToken::new(),
        &NoopProgressSink,
    )?;
    assert_eq!(res1.transaction.status, TransactionStatus::Completed);
    assert!(!root1.join("doc.txt").exists());
    assert_eq!(
        std::fs::read(root1.join("00. Resources/doc.txt"))?,
        b"important payload"
    );
    let moved_item = res1
        .items
        .iter()
        .find(|i| i.op_type == "MOVE_FILE")
        .ok_or("missing move item")?;
    assert_eq!(
        moved_item.transfer_method,
        Some(TransferMethod::CopyVerifyDelete)
    );
    assert!(moved_item.hash_before.is_some());
    assert_eq!(moved_item.hash_before, moved_item.hash_after);

    // 2) Cross-volume corrupt copy -> original preserved, temp deleted!
    let base2 = tempfile::tempdir()?;
    let root2 = base2.path().join("root");
    std::fs::create_dir_all(&root2)?;
    std::fs::write(root2.join("precious.txt"), b"must survive")?;
    let (_, approved2) = build_scan_and_plan(&root2)?;
    let mock_corrupt = FaultMockFs {
        inner: LocalFileSystem,
        cross_volume: true,
        corrupt_copy: true,
        fake_free_bytes: Some(1024 * 1024 * 1024),
        lock_failures_remaining: AtomicUsize::new(0),
    };
    let opts2 = ExecutionOptions::new(base2.path().join("journals"), IntegrityMode::Balanced);
    let res2 = execute_approved_plan(
        "j2",
        &approved2,
        &opts2,
        &mock_corrupt,
        &CancelToken::new(),
        &NoopProgressSink,
    )?;
    assert_eq!(res2.transaction.status, TransactionStatus::PartialFailed);
    assert_eq!(std::fs::read(root2.join("precious.txt"))?, b"must survive");
    assert!(!root2.join("00. Resources/precious.txt").exists());
    assert!(
        res2.items
            .iter()
            .any(|i| i.status == TransactionItemStatus::Failed)
    );

    // 3) Disk full aborts before any mutation.
    let base3 = tempfile::tempdir()?;
    let root3 = base3.path().join("root");
    std::fs::create_dir_all(&root3)?;
    std::fs::write(root3.join("f.txt"), b"stay")?;
    let (_, approved3) = build_scan_and_plan(&root3)?;
    let mock_full = FaultMockFs {
        inner: LocalFileSystem,
        cross_volume: false,
        corrupt_copy: false,
        fake_free_bytes: Some(1024),
        lock_failures_remaining: AtomicUsize::new(0),
    };
    let opts3 = ExecutionOptions::new(base3.path().join("journals"), IntegrityMode::Balanced);
    assert!(
        execute_approved_plan(
            "j3",
            &approved3,
            &opts3,
            &mock_full,
            &CancelToken::new(),
            &NoopProgressSink
        )
        .is_err()
    );
    assert!(root3.join("f.txt").exists());

    // 4) Transient FileLocked retries and succeeds.
    let base4 = tempfile::tempdir()?;
    let root4 = base4.path().join("root");
    std::fs::create_dir_all(&root4)?;
    std::fs::write(root4.join("busy.txt"), b"retry me")?;
    let (_, approved4) = build_scan_and_plan(&root4)?;
    let mock_lock = FaultMockFs {
        inner: LocalFileSystem,
        cross_volume: false,
        corrupt_copy: false,
        fake_free_bytes: Some(1024 * 1024 * 1024),
        lock_failures_remaining: AtomicUsize::new(2),
    };
    let mut opts4 = ExecutionOptions::new(base4.path().join("journals"), IntegrityMode::Balanced);
    opts4.lock_retry_delays_ms = vec![0, 0, 0];
    let res4 = execute_approved_plan(
        "j4",
        &approved4,
        &opts4,
        &mock_lock,
        &CancelToken::new(),
        &NoopProgressSink,
    )?;
    assert_eq!(res4.transaction.status, TransactionStatus::Completed);
    assert!(root4.join("00. Resources/busy.txt").exists());

    Ok(())
}

#[test]
fn journal_tolerates_torn_trailing_line() -> Result<(), Box<dyn std::error::Error>> {
    let base = tempfile::tempdir()?;
    let jpath = base.path().join("tx_torn.ndjson");
    let valid_header = r#"{"type":"TX_HEADER","v":1,"tx_id":"tx_1","plan_id":null,"plan_hash":null,"root_path":"C:\\Root","tx_type":"ORGANIZE","integrity_mode":"Balanced","total_items":1,"ts":"2026-12-20T00:00:00Z"}"#;
    std::fs::write(
        &jpath,
        format!("{valid_header}\n{{\"type\":\"ITEM_INTENT\",\"seq\":"),
    )?;

    let parsed = read_journal(&jpath)?;
    assert!(parsed.truncated_tail);
    assert!(!parsed.is_terminated());
    assert_eq!(parsed.records.len(), 1);
    Ok(())
}
