# FolderPilot Rust 프로젝트 아키텍처 설계

- **문서 상태:** 확정 (사용자 결정 반영 — 2026-12-20)
- **핵심 원칙:** `folderpilot-core`는 Tauri·React·WebView와 완전히 독립된 순수 Rust 라이브러리 크레이트다.

---

## 1. 전체 계층 아키텍처

```text
+---------------------------------------------------------------+
|                React 19 + TypeScript Frontend                 |
|  (Vite + Tailwind CSS + shadcn/ui + Virtualized Table/Tree)   |
|  Dashboard | Analysis | Preview | History | Settings          |
+------------------------------+--------------------------------+
                               | Tauri 2.x IPC
                               | (Commands + Throttled Events)
+------------------------------v--------------------------------+
|               src-tauri (Desktop Application Shell)           |
|  commands/  |  events/  |  state/  |  capabilities/           |
|  - 입력 검증  - AppState  - CancellationToken 관리 - 최소 권한  |
+------------------------------+--------------------------------+
                               | Pure Rust API
+------------------------------v--------------------------------+
|               crates/folderpilot-core (Standalone)            |
|                                                               |
|  platform/ (RootGuard, Windows Reparse/Attr/LongPath/Volume)  |
|  scanner/  -> extractor/ -> classifier/ -> organizer/         |
|  transaction/ (Journal, Executor, Recovery, Undo)             |
|  storage/  (SQLite bundled, Migrations, Repositories)         |
|  models/   | error.rs | events.rs | config.rs | cancel.rs     |
|  ai/       (Phase 10 Optional Provider Trait Boundary)        |
+------------------------------+--------------------------------+
                               |
                               v
+---------------------------------------------------------------+
|         Windows 10/11 File System  &  Local SQLite DB         |
|   (Journal NDJSON: %LOCALAPPDATA%\FolderPilot\journals\)      |
+---------------------------------------------------------------+
```

### 1.1 의존성 방향 규칙 (강제)

- `src/` (Frontend) → `src-tauri/` (IPC 계약만 참조, TS 타입 생성/동기화)
- `src-tauri/` → `folderpilot-core` (단방향 의존)
- `folderpilot-core` → **금지:** `tauri`, `wry`, `tao`, `webkit` 및 UI 관련 크레이트 일체
- 향후 추가 가능한 `crates/folderpilot-cli` → `folderpilot-core` 직접 의존 가능 (아키텍처 독립성 검증 수단)

---

## 2. Rust Workspace 및 디렉터리 구조

```text
FolderPilot/
├── Cargo.toml                         # Workspace root (resolver = "2", shared deps/lints)
├── Cargo.lock
├── deny.toml                          # 의존 크레이트 라이선스·보안 점검 (Phase 1 권장)
├── package.json
├── pnpm-lock.yaml
├── vite.config.ts
├── tsconfig.json
│
├── src/                               # React Frontend (번들 리소스 전용, CDN 금지)
│   ├── components/
│   │   ├── common/                    # Button, Dialog, ProgressBar, Toast, ErrorBanner
│   │   ├── directory/                 # DirectorySelector, DirectoryTree, FileList
│   │   ├── analysis/                  # AnalysisSummary, ClassificationResult, TopicGroupList
│   │   ├── preview/                   # OrganizationPreview, BeforeAfterView, FileMoveList
│   │   └── history/                   # TransactionHistory, UndoDialog, RecoveryBanner
│   ├── pages/                         # Dashboard, AnalysisPage, PreviewPage, HistoryPage, SettingsPage
│   ├── hooks/                         # useTaskProgress, useCancellation, usePagination
│   ├── services/                      # tauriClient.ts (유일한 invoke/listen 래퍼)
│   ├── stores/                        # 경량 UI 상태(세션 ID, 선택 항목, 필터)
│   ├── types/                         # Backend DTO와 1:1 매핑된 TypeScript 타입
│   ├── i18n/                          # ko-KR(기본) / en-US 로컬 번들 리소스 (ADR-14 확정)
│   └── utils/
│
├── src-tauri/                         # Thin Desktop Shell
│   ├── Cargo.toml
│   ├── tauri.conf.json
│   ├── capabilities/
│   │   └── default.json               # 최소 권한: dialog(open only), core:event, fs 쓰기 금지
│   └── src/
│       ├── main.rs
│       ├── lib.rs                     # App setup, logging init, startup recovery check
│       ├── commands/                  # scan.rs, analyze.rs, plan.rs, execute.rs, history.rs, settings.rs
│       ├── events/                    # progress_bridge.rs (throttle 적용)
│       ├── state/                     # AppState (Core Engine handle, active job CancellationToken)
│       └── dto/                       # IPC 에러 응답 구조화 매퍼
│
├── crates/
│   ├── folderpilot-core/              # 독립 핵심 엔진 (Tauri 비의존)
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── error.rs               # CoreError (thiserror)
│   │       ├── config.rs              # EngineConfig, ClassificationConfig, IntegrityMode
│   │       ├── cancel.rs              # CancelToken (atomic/notify 래퍼)
│   │       ├── events.rs              # ProgressEvent, ProgressSink trait
│   │       │
│   │       ├── platform/              # OS 추상화 및 보안 경계
│   │       │   ├── mod.rs
│   │       │   ├── path_guard.rs      # RootGuard: canonicalize, traversal, prefix 검증
│   │       │   ├── fs_ops.rs          # FileSystem trait (테스트/장애 주입 가능)
│   │       │   ├── hash.rs            # BLAKE3 스트리밍/부분 지문/캐시 해싱
│   │       │   └── windows.rs         # Reparse/Junction, Hidden/System/ReadOnly, \\?\ 긴 경로, Volume ID
│   │       │
│   │       ├── scanner/
│   │       │   ├── mod.rs
│   │       │   ├── directory.rs       # walkdir 재귀 탐색, 순환 방지, 제외 규칙
│   │       │   ├── metadata.rs        # 파일 속성/시간/크기 수집
│   │       │   └── unit_detector.rs   # 프로젝트 마커(.git, Cargo.toml 등) 및 이동 단위 감지
│   │       │
│   │       ├── extractor/
│   │       │   ├── mod.rs             # ExtractorRegistry, 크기/타임아웃/catch_unwind 가드
│   │       │   ├── encoding.rs        # BOM + encoding_rs + chardetng (CP949/EUC-KR 대응)
│   │       │   ├── pdf.rs
│   │       │   ├── office_zip.rs      # ZIP bomb 가드 공통 헬퍼
│   │       │   ├── docx.rs
│   │       │   ├── xlsx.rs
│   │       │   ├── pptx.rs
│   │       │   ├── text.rs            # .txt, .md, .csv, .ini, .html/.htm
│   │       │   └── source_code.rs     # .c, .h, .cpp, .hpp, .rs, .py, .json, .xml, .yaml/.yml
│   │       │
│   │       ├── classifier/
│   │       │   ├── mod.rs             # ClassifierEngine, FeaturePipeline
│   │       │   ├── tokenizer.rs       # 한/영 혼합, camelCase/snake_case, 불용어
│   │       │   ├── taxonomy.rs        # 내장 오프라인 기술/업무 키워드 사전 (JSON 임베드)
│   │       │   ├── tfidf.rs           # TF-IDF 벡터화
│   │       │   ├── similarity.rs      # 코사인 유사도, 클러스터링
│   │       │   ├── keyword.rs         # 키워드 추출 및 점수화
│   │       │   ├── confidence.rs      # 신뢰도 산정 및 근거 생성
│   │       │   └── ai_provider.rs     # Phase 10용 Trait (기본 NullProvider)
│   │       │
│   │       ├── organizer/
│   │       │   ├── mod.rs
│   │       │   ├── grouping.rs        # 최소 2개 규칙, Low 강등, 중복 방지
│   │       │   ├── naming.rs          # 00. Resources / 01. Topic, Windows 금지 문자/예약어 치환
│   │       │   └── planning.rs        # OrganizationPlan -> ApprovedPlan 타입 상태 전환
│   │       │
│   │       ├── transaction/
│   │       │   ├── mod.rs
│   │       │   ├── journal.rs         # Append-only NDJSON Journal + fsync
│   │       │   ├── executor.rs        # Plan 실행기 (단일 홉, 충돌 처리, 교차 볼륨)
│   │       │   ├── rollback.rs        # 미완료 트랜잭션 Rollback
│   │       │   ├── undo.rs            # 완료 트랜잭션 Undo (LIFO, 충돌·변조 검사)
│   │       │   └── recovery.rs        # 재시작 시 미완료 Journal 대조 및 복구 제안
│   │       │
│   │       ├── storage/
│   │       │   ├── mod.rs
│   │       │   ├── database.rs        # SQLite 연결(WAL), busy_timeout, 마이그레이션
│   │       │   └── repository.rs      # 세션/메타데이터/분류/계획/트랜잭션 Repo
│   │       │
│   │       └── models/
│   │           ├── mod.rs
│   │           ├── file.rs
│   │           ├── directory.rs
│   │           ├── classification.rs
│   │           ├── plan.rs
│   │           └── transaction.rs
│   │
│   └── folderpilot-cli/               # (선택, 권장) Core 독립 검증용 최소 CLI 하네스
│       ├── Cargo.toml
│       └── src/main.rs
│
├── tests/                             # Workspace 통합 테스트 (임시 디렉터리 전용)
├── docs/
├── Master Prompt FolderPilot.md
├── prompt_요구사항분석.md
└── sample.png
```

---

## 3. Core 크레이트 의존성 선정 원칙 (오프라인·허용적 라이선스)

> **주의:** 구현 시작 시 정확한 최신 안정 버전 및 라이선스를 `cargo-deny`와 함께 확인한다. 아래 목록은 아키텍처 기준 후보군이다.

| 용도 | 후보 크레이트 | 선정 이유 | 유의사항 |
|---|---|---|---|
| 직렬화 | `serde`, `serde_json` | IPC/Journal/DB 직렬화 표준 | - |
| 오류 처리 | `thiserror`, `anyhow` | Core는 `thiserror`, Shell/CLI는 `anyhow` | - |
| 로깅 | `tracing`, `tracing-subscriber`, `tracing-appender` | 구조화 로그 + 로컬 롤링 파일 | 문서 본문 로깅 금지 |
| 해시 | `blake3` | 고성능 무결성 해시, 스트리밍 지원 | - |
| 디렉터리 탐색 | `walkdir` | 재귀 탐색, 심볼릭 링크 제어 | `follow_links(false)` 기본 |
| SQLite | `rusqlite` (`features = ["bundled"]`) | 오프라인 단일 바이너리 내장 | 시스템 DLL 의존 제거 |
| ID/시간 | `uuid` (v4/v7), `chrono` or `time` | 정렬 가능한 트랜잭션 ID, UTC 타임스탬프 | - |
| 정규식 | `regex`, `unicode-normalization` | 토큰화·폴더명 검증·NFC 정규화 | - |
| 인코딩 감지 | `encoding_rs`, `chardetng` | 한국어 `CP949`/`EUC-KR` 대응 | - |
| 병렬 처리 | `rayon` | CPU 집약 추출/해시/TF-IDF 병렬화 | 스레드 수 상한 설정 |
| 비동기 오케스트레이션 | `tokio` (`src-tauri` 중심) | 백그라운드 실행·취소·IPC 브릿지 | Core 블로킹 코드는 `spawn_blocking` 격리 |
| Office ZIP/XML | `zip`, `quick-xml` | `.docx`, `.xlsx`, `.pptx`, `.html`/`.xml` 파싱 | 해제 크기 상한 가드 필수 |
| PDF 추출 | `lopdf` / `pdf-extract` 등 (MIT/Apache) | 순수 Rust 오프라인 추출 | `catch_unwind` + 페이지 상한 + 라이선스 검증 |
| Windows API | `windows-sys` (최소 feature) | Reparse point, Volume ID, File ID, ReadOnly, Disk free space | `platform/windows.rs` 내부로만 격리 |
| 테스트 | `tempfile` | 격리된 임시 디렉터리 테스트 | 실제 사용자 폴더 접근 금지 |

> **GPL/AGPL 배제:** MuPDF, Poppler 정적 링크 등 상용 라이선스 제약이 큰 라이브러리는 기본 채택하지 않는다.

---

## 4. 핵심 인터페이스 및 타입 안전성 설계

### 4.1 Type-State 기반 승인 강제 (Preview ≠ Execute)

```rust
// 개념적 설계 (구현 코드 아님)
pub struct OrganizationPlan { /* preview 전용, executor에 전달 불가 */ }
pub struct ApprovedPlan { /* plan_id, plan_hash, user_overrides, approved_at 포함 */ }

// Execution은 오직 ApprovedPlan만 입력받도록 컴파일 타임 강제
// ApprovedPlan::approve(plan, overrides, confirmation_token) 생성 시점에
// Plan 해시와 현재 파일 시스템 스냅샷 유효성(mtime/size/존재 여부)을 재검증한다.
```

### 4.2 테스트 가능한 `FileSystem` 추상화

- `platform::fs_ops::FileSystem` trait을 통해 `rename`, `copy_with_progress`, `remove_file`, `create_dir_all`, `remove_dir`, `sync_file`, `volume_id`, `free_space` 등을 추상화한다.
- 장점:
  1. 실제 디스크를 채우지 않고 **디스크 공간 부족(`DiskFull`)** 테스트 가능
  2. 다른 드라이브 없이 **교차 볼륨(`CrossVolume`)** 시나리오 테스트 가능
  3. **N번째 이동 직후 크래시/전원 차단 주입** 테스트 가능

### 4.3 `ProgressSink` 및 `CancelToken`

- `folderpilot-core`는 Tauri `AppHandle`을 모른다.
- Core 메서드는 `&dyn ProgressSink`와 `&CancelToken`을 인자로 받는다.
- `src-tauri`는 `ProgressSink` 구현체(`ThrottledTauriEmitter`)를 주입하여 **100ms 간격 또는 1% 단위**로만 Tauri Event를 발행한다.

---

## 5. 스레딩 및 백그라운드 실행 모델 (AMB-13 해결)

```text
Main UI Thread (WebView2)
   ▲  Throttled ProgressEvent (~10 Hz max)
   │
Tauri Command Handler (async fn)
   │  1) 요청 검증 & 단일 Active Job Lock 확인
   │  2) CancellationToken 생성 & AppState 등록
   ▼
tokio::task::spawn_blocking
   │  - Directory Scan (단일 I/O 스레드)
   │  - Content Extract / BLAKE3 (bounded rayon pool, 기본 max(2, cores-1))
   │  - Classifier / Planner (CPU pool)
   │  - Transaction Executor (엄격한 순차 실행 + fsync + journal write)
   │  - SQLite Write (단일 Writer 직렬화, busy_timeout = 5000ms)
   ▼
결과 반환 / Job 종료 정리
```

- **동시 실행 제어:** 동일한 `Root Directory`에 대해 Scan/Analyze/Organize/Undo가 동시에 실행되지 않도록 `RootLock`(in-process Mutex + 선택적 lockfile)을 적용한다.

---

## 6. Tauri 2.x IPC 계약 (Command / Event)

### 6.1 Commands (`invoke`)

| Command | 입력 | 출력 | 비고 |
|---|---|---|---|
| `select_and_validate_root` | `path: String` | `RootInfo` | 정규화, 접근성, 기존 관리 폴더 감지, 볼륨 여유 공간 |
| `start_scan` | `root_id`, `options` | `job_id`, `session_id` | 비동기 백그라운드 시작 |
| `get_scan_items` | `session_id`, `page`, `size`, `filter` | `PagedResult<ScannedItemDto>` | 대용량 목록 가상화 대응 |
| `start_analysis` | `session_id`, `config_overrides` | `job_id` | 추출 + 분류 + 그룹핑 + 계획 수립 (Read-Only) |
| `get_plan_preview` | `plan_id` | `PlanSummaryDto` | 폴더 트리 요약, 경고, 잔류 항목 수 |
| `get_plan_items` | `plan_id`, `page`, `size`, `group_filter` | `PagedResult<PlanItemDto>` | 이동 목록 페이지네이션 |
| `update_plan_overrides` | `plan_id`, `overrides` | `PlanSummaryDto` | Preview 중 사용자 주제 이동/제외 즉시 재계산(최소 2개 규칙 재적용) |
| `execute_plan` | `plan_id`, `plan_hash`, `confirmation` | `job_id`, `transaction_id` | Hash 일치 + 사용자 승인 플래그 검증 필수 |
| `cancel_job` | `job_id` | `bool` | CancelToken 트리거 |
| `list_transactions` | `root_path?`, `page`, `size` | `PagedResult<TransactionDto>` | 이력 조회 |
| `get_transaction_detail` | `transaction_id`, `page`, `size` | `TransactionDetailDto` | 개별 이동 내역 |
| `check_undo_eligibility` | `transaction_id` | `UndoPreflightDto` | LIFO, 존재/충돌/해시 변조 사전 점검 |
| `execute_undo` | `transaction_id`, `confirmation`, `conflict_policy` | `job_id` | Undo 실행 |
| `check_pending_recovery` | - | `Vec<PendingRecoveryDto>` | 앱 시작 시 미완료 Journal 감지 |
| `resolve_recovery` | `transaction_id`, `action` | `job_id` | `Rollback` / `Resume` / `DismissWithAudit` |
| `get_settings` / `update_settings` | `AppSettingsDto` | `AppSettingsDto` | 신뢰도 임계값, 제외 패턴, 무결성 모드 등 |

### 6.2 Events (`listen`)

| Event Name | Payload | 발행 주기 |
|---|---|---|
| `fp://job-progress` | `{ jobId, phase, current, total, percent, message, currentItem }` | 최소 100ms / 1% 스로틀 |
| `fp://job-warning` | `{ jobId, code, path, message }` | 배치 버퍼(최대 20건/틱) |
| `fp://job-completed` | `{ jobId, phase, summaryId, cancelled, warningCount, errorCount }` | 종료 시 1회 |
| `fp://job-failed` | `{ jobId, errorCode, userMessage, recoverable }` | 실패 시 1회 |

---

## 7. 오류 체계 (`CoreError`) 및 로깅 정책

### 7.1 오류 분류 (Master Prompt §10.2 정합)

```text
CoreError
├── FileSystem { code, path, source }         # 일반 I/O 오류
├── PathOutsideRoot { attempted, root }       # 보안 경계 위반 (즉시 중단)
├── PermissionDenied { path }                 # 개별 항목 스킵 가능
├── FileLocked { path }                       # 재시도 후 스킵 / 실행 시 중단 옵션
├── UnsupportedFormat { path, extension }     # 메타데이터 폴백
├── Extraction { path, reason }               # Timeout / Encrypted / Corrupt / TooLarge / NoText
├── Classification { reason }
├── PlanStale { plan_id, reason }             # Preview 이후 파일 변경됨
├── Transaction { tx_id, reason }             # 무결성/저널 오류 (즉시 중단)
├── Rollback { tx_id, item_id, reason }
├── UndoConflict { tx_id, conflicts }
├── Database { source }
└── Cancelled
```

- **계속 진행 vs 즉시 중단:**
  - 스캔/추출 오류 → 경고 기록 후 **계속 진행**
  - `PathOutsideRoot`, `JournalWriteFailed`, `HashMismatchAfterCopy`, `DiskFull` → 데이터 보호를 위해 **즉시 중단**

### 7.2 구조화 로깅 (`tracing`)

- 로그 저장 위치: `%LOCALAPPDATA%\FolderPilot\logs\folderpilot.log` (일자별 롤링, 최대 보존 용량/일수 제한)
- 필수 필드: `timestamp`, `level`, `target(module)`, `operation_id`, `transaction_id`, `error_code`, `message`
- 개인정보 보호: 문서 추출 텍스트 전문 및 불필요한 사용자 민감 정보는 절대 로그에 출력하지 않는다.

---

## 8. 보안 및 오프라인 Capability 설계 (`src-tauri/capabilities/default.json`)

- `core:default` (최소 창/이벤트 권한)
- `dialog:allow-open` (네이티브 폴더 선택기 전용)
- **명시적 차단:** `shell:*` 불허, `@tauri-apps/plugin-fs` 쓰기 권한 미부여, 외부 HTTP fetch/CSP 원격 스크립트 금지
- **CSP (오프라인 강제):** `default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; font-src 'self'; connect-src 'self' ipc: http://ipc.localhost;` (외부 CDN/원격 리소스 로드 원천 차단)
- **Backend 경로 재검증:** 모든 IPC의 경로 입력은 `RootGuard`를 통과하지 않으면 절대 파일 시스템 API에 전달되지 않는다.
