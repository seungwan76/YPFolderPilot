//! Phase 8 integration tests for LIFO Undo, Rollback, conflicts, and Crash Recovery.

use folderpilot_core::{
    cancel::CancelToken,
    config::{IntegrityMode, MoveUnitMode, RerunMode},
    events::NoopProgressSink,
    models::{
        ApprovedPlan, ClassificationEvidence, ClassificationResult, ClassifierSource,
        ConfidenceTier, ExecutionOptions, PlanningOptions, ScanOptions, TransactionStatus,
        TransactionType, TransferMethod,
    },
    organizer::build_organization_plan,
    platform::LocalFileSystem,
    scanner::scan_directory,
    transaction::{
        JOURNAL_VERSION, JournalRecord, JournalWriter, RecoveryItemState, UndoConflictKind,
        UndoConflictPolicy, check_undo_eligibility, cleanup_verified_temp_files,
        execute_approved_plan, execute_reverse_transaction, journal_now, mark_journal_resolved,
        rollback_transaction, scan_pending_recoveries,
    },
};
use std::path::Path;

fn organize_dir(
    root: &Path,
    journals: &Path,
    mode: IntegrityMode,
) -> Result<folderpilot_core::transaction::TransactionExecutionOutput, Box<dyn std::error::Error>> {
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
    let opts = ExecutionOptions::new(journals.to_path_buf(), mode);
    let out = execute_approved_plan(
        "job_exec",
        &approved,
        &opts,
        &LocalFileSystem,
        &CancelToken::new(),
        &NoopProgressSink,
    )?;
    Ok(out)
}

#[test]
fn undo_restores_exact_structure_and_empty_dirs_but_preserves_new_user_files()
-> Result<(), Box<dyn std::error::Error>> {
    let base = tempfile::tempdir()?;
    let root = base.path().join("root");
    let journals = base.path().join("journals");
    std::fs::create_dir_all(root.join("sub_old"))?;
    std::fs::write(root.join("sub_old/drv_a.c"), b"driver a content")?;
    std::fs::write(root.join("drv_b.c"), b"driver b content")?;

    let exec_out = organize_dir(&root, &journals, IntegrityMode::Paranoid)?;
    assert!(root.join("01. Code/Embedded Linux/drv_a.c").exists());
    assert!(!root.join("sub_old").exists());

    // User adds a brand new file inside the created topic folder after organizing.
    std::fs::write(
        root.join("01. Code/Embedded Linux/user_added.txt"),
        b"keep me",
    )?;

    let preflight = check_undo_eligibility(
        &exec_out.transaction,
        &exec_out.items,
        false,
        &LocalFileSystem,
    );
    assert!(preflight.eligible);

    let opts = ExecutionOptions::new(journals, IntegrityMode::Paranoid);
    let undo_out = execute_reverse_transaction(
        "job_undo",
        TransactionType::Undo,
        &exec_out.transaction,
        &exec_out.items,
        false,
        UndoConflictPolicy::Abort,
        &opts,
        &LocalFileSystem,
        &CancelToken::new(),
        &NoopProgressSink,
    )?;

    assert_eq!(undo_out.transaction.status, TransactionStatus::Completed);
    // Original structure & bytes restored cleanly!
    assert_eq!(
        std::fs::read(root.join("sub_old/drv_a.c"))?,
        b"driver a content"
    );
    assert_eq!(std::fs::read(root.join("drv_b.c"))?, b"driver b content");
    // Created topic folder MUST remain because user placed a new file in it!
    assert_eq!(
        std::fs::read(root.join("01. Code/Embedded Linux/user_added.txt"))?,
        b"keep me"
    );
    Ok(())
}

#[test]
fn undo_detects_lifo_missing_occupied_and_modified_conflicts()
-> Result<(), Box<dyn std::error::Error>> {
    let base = tempfile::tempdir()?;
    let root = base.path().join("root");
    let journals = base.path().join("journals");
    std::fs::create_dir_all(&root)?;
    std::fs::write(root.join("drv_1.c"), b"one")?;
    std::fs::write(root.join("drv_2.c"), b"two")?;

    let exec_out = organize_dir(&root, &journals, IntegrityMode::Paranoid)?;

    // 1) LIFO block when newer active tx exists.
    let lifo = check_undo_eligibility(
        &exec_out.transaction,
        &exec_out.items,
        true,
        &LocalFileSystem,
    );
    assert!(!lifo.eligible);
    assert!(lifo.lifo_blocked);

    // 2) Source occupied + target modified after move.
    std::fs::write(root.join("drv_1.c"), b"new file at old path")?;
    std::fs::write(
        root.join("01. Code/Embedded Linux/drv_2.c"),
        b"EDITED_CONTENT",
    )?;

    let pre = check_undo_eligibility(
        &exec_out.transaction,
        &exec_out.items,
        false,
        &LocalFileSystem,
    );
    assert!(!pre.eligible);
    assert!(
        pre.conflicts
            .iter()
            .any(|c| c.kind == UndoConflictKind::SourceOccupied)
    );
    assert!(
        pre.conflicts
            .iter()
            .any(|c| c.kind == UndoConflictKind::ModifiedAfterMove)
    );

    // Abort policy must refuse to overwrite.
    let opts = ExecutionOptions::new(journals, IntegrityMode::Balanced);
    assert!(
        execute_reverse_transaction(
            "job_abort",
            TransactionType::Undo,
            &exec_out.transaction,
            &exec_out.items,
            false,
            UndoConflictPolicy::Abort,
            &opts,
            &LocalFileSystem,
            &CancelToken::new(),
            &NoopProgressSink,
        )
        .is_err()
    );
    assert_eq!(
        std::fs::read(root.join("drv_1.c"))?,
        b"new file at old path"
    );

    // RenameOnConflict restores without overwriting new file.
    let renamed = execute_reverse_transaction(
        "job_ren",
        TransactionType::Undo,
        &exec_out.transaction,
        &exec_out.items,
        false,
        UndoConflictPolicy::RenameOnConflict,
        &opts,
        &LocalFileSystem,
        &CancelToken::new(),
        &NoopProgressSink,
    )?;
    assert_eq!(renamed.transaction.status, TransactionStatus::Completed);
    assert_eq!(
        std::fs::read(root.join("drv_1.c"))?,
        b"new file at old path"
    );
    assert_eq!(std::fs::read(root.join("drv_1 (1).c"))?, b"one");

    // Rollback helper runs cleanly on completed/partial records.
    let rb = rollback_transaction(
        "job_rb",
        &exec_out.transaction,
        &exec_out.items,
        &opts,
        &LocalFileSystem,
        &CancelToken::new(),
        &NoopProgressSink,
    )?;
    assert_eq!(rb.transaction.tx_type, TransactionType::Rollback);
    Ok(())
}

#[test]
fn crash_recovery_decision_table_handles_all_states_safely()
-> Result<(), Box<dyn std::error::Error>> {
    let base = tempfile::tempdir()?;
    let root = base.path().join("root");
    let journals = base.path().join("journals");
    std::fs::create_dir_all(root.join("00. Resources"))?;

    let f_not_moved = root.join("not_moved.txt");
    let f_moved_dst = root.join("00. Resources/moved_unlogged.txt");
    let f_tmp_src = root.join("copy_src.txt");
    let f_tmp_left = root.join("00. Resources/copy_dst.txt.fp_tmp_tx1");
    let f_dup_same_src = root.join("dup_same.txt");
    let f_dup_same_dst = root.join("00. Resources/dup_same.txt");
    let f_dup_diff_src = root.join("dup_diff.txt");
    let f_dup_diff_dst = root.join("00. Resources/dup_diff.txt");

    std::fs::write(&f_not_moved, b"stay")?;
    std::fs::write(&f_moved_dst, b"moved")?;
    std::fs::write(&f_tmp_src, b"orig")?;
    std::fs::write(&f_tmp_left, b"partial")?;
    std::fs::write(&f_dup_same_src, b"IDENTICAL")?;
    std::fs::write(&f_dup_same_dst, b"IDENTICAL")?;
    std::fs::write(&f_dup_diff_src, b"ORIGINAL_A")?;
    std::fs::write(&f_dup_diff_dst, b"MODIFIED_B")?;

    let mut w = JournalWriter::create(&journals, "tx_crash_1")?;
    w.append_synced(&JournalRecord::TxHeader {
        v: JOURNAL_VERSION,
        tx_id: "tx_crash_1".to_string(),
        plan_id: None,
        plan_hash: None,
        root_path: root.display().to_string(),
        tx_type: "ORGANIZE".to_string(),
        integrity_mode: "Balanced".to_string(),
        total_items: 5,
        ts: journal_now(),
    })?;

    let entries = [
        (
            1,
            &f_not_moved,
            root.join("00. Resources/not_moved.txt"),
            None,
            "INTENT_LOGGED",
        ),
        (
            2,
            &root.join("moved_unlogged.txt"),
            f_moved_dst.clone(),
            None,
            "INTENT_LOGGED",
        ),
        (
            3,
            &f_tmp_src,
            root.join("00. Resources/copy_dst.txt"),
            Some(&f_tmp_left),
            "COPYING",
        ),
        (
            4,
            &f_dup_same_src,
            f_dup_same_dst.clone(),
            None,
            "COPIED_VERIFIED",
        ),
        (
            5,
            &f_dup_diff_src,
            f_dup_diff_dst.clone(),
            None,
            "COPIED_VERIFIED",
        ),
    ];

    for (seq, src, dst, tmp, phase) in entries {
        w.append_synced(&JournalRecord::PlanItem {
            seq,
            item_id: format!("ti_{seq}"),
            op: "MOVE_FILE".to_string(),
            src: src.display().to_string(),
            planned_target: dst.display().to_string(),
            size: 10,
            ts: journal_now(),
        })?;
        w.append_synced(&JournalRecord::ItemIntent {
            seq,
            item_id: format!("ti_{seq}"),
            actual_target: dst.display().to_string(),
            method: TransferMethod::RenameAtomic,
            file_id: None,
            hash_before: None,
            ts: journal_now(),
        })?;
        if let Some(t) = tmp {
            w.append_synced(&JournalRecord::ItemCopying {
                seq,
                item_id: format!("ti_{seq}"),
                temp_path: t.display().to_string(),
                ts: journal_now(),
            })?;
        }
        if phase == "COPIED_VERIFIED" {
            w.append_synced(&JournalRecord::ItemCopiedVerified {
                seq,
                item_id: format!("ti_{seq}"),
                actual_target: dst.display().to_string(),
                hash_after: "dummy".to_string(),
                ts: journal_now(),
            })?;
        }
    }
    drop(w);

    // Append torn trailing line simulating abrupt power loss.
    let mut raw = std::fs::read_to_string(journals.join("tx_crash_1.ndjson"))?;
    raw.push_str(r#"{"type":"ITEM_DONE","seq":2"#);
    std::fs::write(journals.join("tx_crash_1.ndjson"), raw)?;

    let recoveries = scan_pending_recoveries(&journals, &LocalFileSystem);
    assert_eq!(recoveries.len(), 1);
    let rec = &recoveries[0];
    assert!(rec.truncated_tail);
    assert!(rec.has_manual_conflict);

    let state_of = |seq: u32| rec.items.iter().find(|i| i.seq == seq).map(|i| i.state);
    assert_eq!(state_of(1), Some(RecoveryItemState::NotMoved));
    assert_eq!(state_of(2), Some(RecoveryItemState::MovedUnlogged));
    assert_eq!(state_of(3), Some(RecoveryItemState::TempLeftover));
    assert_eq!(state_of(4), Some(RecoveryItemState::DuplicateVerified));
    assert_eq!(state_of(5), Some(RecoveryItemState::ManualConflict));

    // Safe temp cleanup deletes ONLY `.fp_tmp_` while keeping original intact.
    let cleaned = cleanup_verified_temp_files(rec, &LocalFileSystem)?;
    assert_eq!(cleaned, 1);
    assert!(!f_tmp_left.exists());
    assert!(f_tmp_src.exists());
    // Differing duplicate pair MUST remain untouched.
    assert!(f_dup_diff_src.exists());
    assert!(f_dup_diff_dst.exists());

    // Mark resolved and confirm no longer pending.
    mark_journal_resolved(Path::new(&rec.journal_path), &rec.tx_id, "tx_resolver")?;
    assert!(scan_pending_recoveries(&journals, &LocalFileSystem).is_empty());
    Ok(())
}
