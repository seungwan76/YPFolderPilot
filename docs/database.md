# FolderPilot 데이터베이스(SQLite) 및 영속화 설계

- **문서 상태:** 확정 (사용자 결정 반영 — 2026-12-20)
- **엔진:** SQLite (`rusqlite` with `bundled` feature — 완전 오프라인 단일 바이너리)
- **파일 위치:** `%LOCALAPPDATA%\FolderPilot\data\folderpilot.db`
- **저널 분리 원칙:** SQLite DB는 메타데이터·캐시·이력 조회의 **색인/저장소**이며, 실행 중 크래시 복구의 **1차 권위 원본(Source of Truth)** 은 별도의 Append-only NDJSON Transaction Journal 파일(`%LOCALAPPDATA%\FolderPilot\journals\<tx_id>.ndjson`)이다.

---

## 1. PRAGMA 및 연결 설정

```sql
PRAGMA journal_mode = WAL;          -- 동시 읽기 및 안정적 쓰기
PRAGMA synchronous = FULL;          -- 트랜잭션 메타데이터 내구성 우선
PRAGMA foreign_keys = ON;           -- 참조 무결성 강제
PRAGMA busy_timeout = 5000;         -- 잠금 경합 대기
PRAGMA temp_store = MEMORY;
```

- **마이그레이션:** `schema_migrations` 테이블로 버전을 순차 관리하며 앱 시작 시 자동 적용(백업 후 실행 권장).
- **쓰기 직렬화:** 단일 Writer 채널 또는 Mutex로 SQLite 쓰기 경합을 방지한다.

---

## 2. ERD 개요

```mermaid
erDiagram
    settings ||--o{ scan_sessions : configures
    scan_sessions ||--o{ file_metadata : collects
    scan_sessions ||--o{ classification_results : produces
    scan_sessions ||--o{ organization_plans : generates
    file_metadata ||--o| classification_results : classified_as
    organization_plans ||--o{ plan_items : contains
    organization_plans ||--o{ transactions : executes_as
    transactions ||--o{ transaction_items : records
    transactions ||--o| transactions : undone_by
```

---

## 3. 테이블 스키마 정의

### 3.1 `schema_migrations`
```sql
CREATE TABLE IF NOT EXISTS schema_migrations (
    version     INTEGER PRIMARY KEY,
    applied_at  TEXT NOT NULL,
    description TEXT NOT NULL
);
```

### 3.2 `settings`
애플리케이션 전역 설정 (키-값 JSON 구조로 확장성 확보).
```sql
CREATE TABLE IF NOT EXISTS settings (
    key         TEXT PRIMARY KEY,
    value_json  TEXT NOT NULL,
    updated_at  TEXT NOT NULL
);
```
주요 키 예시:
- `classification.thresholds` (`{ "high": 0.72, "medium": 0.45 }`)
- `classification.medium_default_action` (`"topic_with_warning"` | `"keep_in_resources"`)
- `organizer.move_unit_mode` (`"smart_unit"` | `"preserve_folders"` | `"flatten_all"`, 기본 `"smart_unit"`)
- `organizer.rerun_mode` (`"incremental"` | `"full_reorganize"`, 기본 `"incremental"`)
- `organizer.reclassify_resources_on_rerun` (`true` — `Incremental` 재실행 시 `00. Resources/` 내부 항목을 재분류 후보에 포함, 기본 ON)
- `organizer.remove_empty_dirs` (`true` — 이동 후 새로 완전히 비게 된 디렉터리만 삭제 제안, Undo 복원)
- `integrity.mode` (`"balanced"` | `"paranoid"`, 기본 `"balanced"`)
- `scanner.exclude_patterns` (glob 배열)
- `scanner.include_hidden` (`false`)
- `ui.language` (`"ko-KR"` | `"en-US"`, 기본 `"ko-KR"`)
- `ui.theme` (`"dark"` | `"light"` | `"system"`, 기본 `"dark"`)
- `ai.enabled` (`false` — Phase 10 전까지 항상 비활성)

### 3.3 `scan_sessions`
```sql
CREATE TABLE IF NOT EXISTS scan_sessions (
    id              TEXT PRIMARY KEY,   -- UUID v7
    root_path       TEXT NOT NULL,      -- Canonicalized Root Path
    volume_id       TEXT,               -- 볼륨 식별자
    move_unit_mode  TEXT NOT NULL,
    rerun_mode      TEXT NOT NULL,
    status          TEXT NOT NULL,      -- SCANNING | COMPLETED | CANCELLED | FAILED
    total_files     INTEGER NOT NULL DEFAULT 0,
    total_dirs      INTEGER NOT NULL DEFAULT 0,
    total_bytes     INTEGER NOT NULL DEFAULT 0,
    warning_count   INTEGER NOT NULL DEFAULT 0,
    error_count     INTEGER NOT NULL DEFAULT 0,
    started_at      TEXT NOT NULL,
    completed_at    TEXT
);
CREATE INDEX idx_scan_sessions_root ON scan_sessions(root_path, started_at DESC);
```

### 3.4 `file_metadata`
스캔된 파일 및 원자 단위 폴더 레코드.
```sql
CREATE TABLE IF NOT EXISTS file_metadata (
    id                  TEXT PRIMARY KEY,
    session_id          TEXT NOT NULL REFERENCES scan_sessions(id) ON DELETE CASCADE,
    parent_item_id      TEXT,               -- 상위 폴더 항목 참조 (논리 트리)
    relative_path       TEXT NOT NULL,      -- Root 기준 상대 경로 (정규화 '/' 구분)
    absolute_path       TEXT NOT NULL,
    name                TEXT NOT NULL,
    extension           TEXT,               -- 소문자, 점 제외 (예: "pdf")
    entry_type          TEXT NOT NULL,      -- FILE | DIR | SYMLINK | JUNCTION | OTHER
    move_unit_role      TEXT NOT NULL,      -- MOVE_TARGET | CONTAINER_FLATTENED | ATOMIC_FOLDER | SKIPPED_LINK | PROTECTED
    size_bytes          INTEGER NOT NULL DEFAULT 0,
    depth               INTEGER NOT NULL,
    created_at          TEXT,
    modified_at         TEXT,
    attributes_json     TEXT,               -- hidden, system, read_only, reparse_tag 등
    file_id             TEXT,               -- OS 파일 식별자 (NTFS file index)
    blake3_hash         TEXT,               -- 전체 해시 (필요 시 지연 계산)
    partial_fingerprint TEXT,               -- 대용량 빠른 변경 감지용 지문
    scan_status         TEXT NOT NULL,      -- OK | PERMISSION_DENIED | CORRUPT | LINK_SKIPPED | EXCLUDED | MANAGED_EXISTING
    extraction_status   TEXT NOT NULL DEFAULT 'PENDING',
                                            -- PENDING | OK | UNSUPPORTED | NO_TEXT | TOO_LARGE | TIMEOUT | ENCRYPTED | ERROR | SKIPPED
    extracted_char_len  INTEGER NOT NULL DEFAULT 0,
    extraction_error    TEXT,
    UNIQUE(session_id, relative_path)
);
CREATE INDEX idx_file_meta_session_role ON file_metadata(session_id, move_unit_role);
CREATE INDEX idx_file_meta_session_ext  ON file_metadata(session_id, extension);
```

### 3.5 `extraction_cache` (성능 최적화용 영속 캐시)
동일 파일이 변경되지 않았을 때 PDF/Office 재파싱과 해시 재계산을 생략한다.
```sql
CREATE TABLE IF NOT EXISTS extraction_cache (
    cache_key           TEXT PRIMARY KEY,   -- absolute_path + size_bytes + modified_at (또는 blake3)
    blake3_hash         TEXT,
    extractor_version   TEXT NOT NULL,      -- 파서 변경 시 무효화용
    extraction_status   TEXT NOT NULL,
    extracted_keywords  TEXT,               -- 원문 전체 대신 상위 키워드/토큰 통계 JSON만 저장
    summary_hash        TEXT,
    updated_at          TEXT NOT NULL
);
```
> **개인정보·용량 원칙:** 문서 본문 원문 전체를 SQLite에 영구 보관하지 않는다. 분류에 필요한 토큰 빈도/상위 키워드 요약만 캐싱한다.

### 3.6 `classification_results`
```sql
CREATE TABLE IF NOT EXISTS classification_results (
    id                  TEXT PRIMARY KEY,
    session_id          TEXT NOT NULL REFERENCES scan_sessions(id) ON DELETE CASCADE,
    file_meta_id        TEXT NOT NULL REFERENCES file_metadata(id) ON DELETE CASCADE,
    topic_key           TEXT,               -- 정규화된 내부 주제 키 (NULL = Unclassified)
    topic_label         TEXT,               -- 표시용 주제명 (예: "Embedded Linux")
    confidence_score    REAL NOT NULL,      -- 0.0 ~ 1.0
    confidence_tier     TEXT NOT NULL,      -- HIGH | MEDIUM | LOW | UNCLASSIFIED
    classifier_source   TEXT NOT NULL,      -- LOCAL_HYBRID | TAXONOMY | CLUSTER | AI_OPTIONAL
    evidence_json       TEXT NOT NULL,      -- 기여 특성, 매칭 키워드, 유사 이웃 목록
    classified_at       TEXT NOT NULL,
    UNIQUE(session_id, file_meta_id)
);
CREATE INDEX idx_class_session_topic ON classification_results(session_id, topic_key);
```

### 3.7 `organization_plans` & `plan_items`
Preview 시점의 불변(또는 해시 추적) 계획과 사용자 오버라이드를 보관한다.
```sql
CREATE TABLE IF NOT EXISTS organization_plans (
    id                  TEXT PRIMARY KEY,
    session_id          TEXT NOT NULL REFERENCES scan_sessions(id) ON DELETE CASCADE,
    root_path           TEXT NOT NULL,
    plan_hash           TEXT NOT NULL,      -- 승인 검증용 전체 계획 SHA/BLAKE3
    status              TEXT NOT NULL,      -- DRAFT | PREVIEWED | APPROVED | EXECUTED | SUPERSEDED
    topic_count         INTEGER NOT NULL DEFAULT 0,
    move_count          INTEGER NOT NULL DEFAULT 0,
    resources_count     INTEGER NOT NULL DEFAULT 0,
    empty_dir_rm_count  INTEGER NOT NULL DEFAULT 0,
    warning_count       INTEGER NOT NULL DEFAULT 0,
    created_at          TEXT NOT NULL,
    approved_at         TEXT
);

CREATE TABLE IF NOT EXISTS plan_items (
    id                  TEXT PRIMARY KEY,
    plan_id             TEXT NOT NULL REFERENCES organization_plans(id) ON DELETE CASCADE,
    file_meta_id        TEXT,               -- REMOVE_EMPTY_DIR의 경우 NULL 가능
    seq_order           INTEGER NOT NULL,
    op_type             TEXT NOT NULL,      -- MOVE_FILE | MOVE_DIR | REMOVE_EMPTY_DIR | CREATE_DIR
    source_rel_path     TEXT NOT NULL,
    target_rel_path     TEXT NOT NULL,
    topic_folder        TEXT,               -- 예: "01. Embedded Linux" 또는 "00. Resources"
    confidence_tier     TEXT,
    user_override       INTEGER NOT NULL DEFAULT 0,
    enabled             INTEGER NOT NULL DEFAULT 1,
    collision_strategy  TEXT NOT NULL,      -- NONE | AUTO_RENAME
    warning_code        TEXT,
    warning_message     TEXT
);
CREATE INDEX idx_plan_items_plan_seq ON plan_items(plan_id, seq_order);
```

### 3.8 `transactions` & `transaction_items`
실행 이력, Rollback, Undo 및 Crash Recovery 대조에 사용된다.
```sql
CREATE TABLE IF NOT EXISTS transactions (
    id                  TEXT PRIMARY KEY,   -- tx_<uuidv7>
    plan_id             TEXT REFERENCES organization_plans(id),
    root_path           TEXT NOT NULL,
    tx_type             TEXT NOT NULL,      -- ORGANIZE | UNDO | ROLLBACK
    parent_tx_id        TEXT REFERENCES transactions(id), -- UNDO/ROLLBACK 대상 원본 TX
    journal_path        TEXT NOT NULL,      -- 외부 NDJSON 저널 절대 경로
    status              TEXT NOT NULL,      -- PREPARING | EXECUTING | COMPLETED | PARTIAL_FAILED | CANCELLED | ROLLED_BACK | UNDONE | NEEDS_RECOVERY
    integrity_mode      TEXT NOT NULL,
    total_items         INTEGER NOT NULL,
    succeeded_items     INTEGER NOT NULL DEFAULT 0,
    failed_items        INTEGER NOT NULL DEFAULT 0,
    skipped_items       INTEGER NOT NULL DEFAULT 0,
    rollback_eligible   INTEGER NOT NULL DEFAULT 0,
    started_at          TEXT NOT NULL,
    completed_at        TEXT,
    error_summary       TEXT
);
CREATE INDEX idx_tx_root_started ON transactions(root_path, started_at DESC);
CREATE INDEX idx_tx_status       ON transactions(status);

CREATE TABLE IF NOT EXISTS transaction_items (
    id                  TEXT PRIMARY KEY,
    transaction_id      TEXT NOT NULL REFERENCES transactions(id) ON DELETE CASCADE,
    seq_order           INTEGER NOT NULL,
    op_type             TEXT NOT NULL,      -- CREATE_DIR | MOVE_FILE | MOVE_DIR | REMOVE_EMPTY_DIR
    transfer_method     TEXT,               -- RENAME_ATOMIC | COPY_VERIFY_DELETE | MKDIR | RMDIR
    source_path         TEXT NOT NULL,      -- 실행 전 정규화 절대 경로
    planned_target_path TEXT NOT NULL,
    actual_target_path  TEXT,               -- 충돌 대체명 적용 후 실제 경로
    size_bytes          INTEGER NOT NULL DEFAULT 0,
    hash_before         TEXT,               -- 실행 전 BLAKE3 (또는 null)
    hash_after          TEXT,               -- 실행 후 검증 BLAKE3 (교차 볼륨 필수)
    file_id_before      TEXT,
    status              TEXT NOT NULL,      -- PENDING | INTENT_LOGGED | COPYING | COPIED_VERIFIED | MOVED | FAILED | SKIPPED | ROLLED_BACK | UNDONE
    error_code          TEXT,
    error_message       TEXT,
    updated_at          TEXT NOT NULL
);
CREATE INDEX idx_tx_items_tx_seq ON transaction_items(transaction_id, seq_order);
```

---

## 4. SQLite ↔ Journal 불일치 해소 규칙

1. 실행 전 항상 `journals/<tx_id>.ndjson`에 헤더와 전체 계획을 기록·`fsync`한 뒤 SQLite `transactions` 상태를 `EXECUTING`으로 변경한다.
2. 각 항목 이동 직전 Journal에 `INTENT_LOGGED`를 `fsync`하고, 이동 완료 직후 `MOVED`를 `fsync`한 뒤 SQLite를 갱신한다.
3. 앱 재시작 시 SQLite에 `EXECUTING` / `PREPARING` / `NEEDS_RECOVERY` 상태가 있거나, Journal 파일에 종료 레코드(`TX_COMMITTED` / `TX_CANCELLED` / `TX_FAILED` / `TX_ROLLED_BACK`)가 없는 경우 **Journal을 1차 근거로 삼아** 실제 파일 시스템 상태를 검증하고 SQLite 상태를 동기화한다.
4. 상세 복구 결정표는 [transaction-and-recovery.md](./transaction-and-recovery.md)를 참조한다.
