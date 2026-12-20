# FolderPilot 개발 단계별 작업 계획 및 테스트/완료 조건

- **문서 상태:** 확정 (사용자 결정 반영 — 2026-12-20)
- **기반:** [Master Prompt FolderPilot.md §12, §13, §20](../Master%20Prompt%20FolderPilot.md)
- **개선 사항:** AMB-10 분석 결과를 반영하여 **SQLite 마이그레이션, 로깅, `RootGuard`, `FileSystem` 추상화**를 Phase 1~2에 선행 배치한다.

---

## 1. 단계 의존성 다이어그램

```mermaid
flowchart LR
    P1["Phase 1: Foundation + DB + Logging"] --> P2["Phase 2: Scanner + RootGuard"]
    P2 --> P3["Phase 3: Content Extractor"]
    P3 --> P4["Phase 4: Classification Engine"]
    P4 --> P5["Phase 5: Grouping & Planning"]
    P5 --> P6["Phase 6: Preview UI (Read-Only)"]
    P2 --> P7["Phase 7: Safe File Ops & Journal"]
    P5 --> P7
    P6 --> P7
    P7 --> P8["Phase 8: Undo & Crash Recovery"]
    P8 --> P9["Phase 9: Commercial UI & Offline Packaging"]
    P9 --> P10["Phase 10: Optional AI Integration"]
```

---

## 2. 공통 검증 게이트 (모든 Phase 완료 시 필수)

- **Rust:**
  - `cargo fmt --all --check`
  - `cargo clippy --workspace --all-targets --all-features -- -D warnings`
  - `cargo test --workspace`
  - (도입 시) `cargo deny check licenses`
- **Frontend:**
  - `pnpm lint`
  - `pnpm typecheck`
  - `pnpm build`
- **Tauri (UI/IPC 변경 Phase):**
  - `cargo tauri build` (또는 최소 `cargo check --manifest-path src-tauri/Cargo.toml`)
- **공통 규칙:** 테스트는 반드시 `tempfile` 등 격리된 임시 디렉터리에서만 실행하며, 실제 실행하지 않은 검증을 완료로 보고하지 않는다.

---

## 3. 단계별 상세 계획, 테스트 및 완료 조건 (Definition of Done)

### Phase 1: Project Foundation (기반 + DB 골격 + 로깅)

- **주요 작업:**
  1. Rust Workspace (`Cargo.toml`, `crates/folderpilot-core`, `src-tauri`, 선택 `folderpilot-cli`) 구성
  2. React + TypeScript + Vite + Tailwind CSS + shadcn/ui 초기화 (CDN/원격 폰트 제거)
  3. Tauri 2.x Capability 최소 권한 및 오프라인 CSP 설정
  4. `CoreError`, `CancelToken`, `ProgressSink`, `tracing` 롤링 로거 구성
  5. `storage/` SQLite(`bundled`), WAL, `schema_migrations` 및 초기 마이그레이션 구현
  6. 기본 IPC 왕복(`ping` / `get_app_info` / `get_settings`) 및 진행률 스로틀링 브릿지 검증
- **필수 테스트:**
  - Unit: SQLite 마이그레이션 생성·재실행(idempotency), 설정 CRUD, `CoreError` 매핑
  - Check: `folderpilot-core` `Cargo.toml` 및 의존 트리에 `tauri`/`wry` 미포함 확인
- **완료 조건 (DoD):**
  - Windows에서 앱 창 정상 실행
  - `folderpilot-core` 단독 `cargo test` 통과
  - Frontend ↔ Tauri Command ↔ Core 왕복 및 오프라인 CSP 위반 0건 확인

---

### Phase 2: Directory Scanner & Security Guard

- **주요 작업:**
  1. `platform::path_guard::RootGuard` (canonicalize, traversal 차단, prefix 검증)
  2. `platform::fs_ops::FileSystem` trait 및 Windows 구현(`platform/windows.rs`: Reparse/Junction, Hidden/System/ReadOnly, `\\?\` 긴 경로, `volume_id`, `file_id`, `free_space`)
  3. `scanner/` (`walkdir`, 메타데이터 수집, 순환 방지, 제외 패턴, 기존 관리 폴더 감지)
  4. `scanner/unit_detector.rs` (프로젝트 마커 기반 `ATOMIC_FOLDER` vs `CONTAINER_FLATTENED`)
  5. 스캔 결과 SQLite 저장 + 페이지네이션 IPC + Dashboard/FileList 기본 UI
- **필수 테스트:**
  - Unit: `RootGuard` 탈출 차단(`..`, 절대 경로, prefix 함정 `C:\foo` vs `C:\foobar`), 프로젝트 마커 감지
  - Integration (임시 디렉터리): 빈 폴더, 깊은 계층, 긴 경로(260자+), 심볼릭 링크/Junction 미추적 및 순환 방지, 읽기 전용/숨김/시스템 파일 분류, 접근 권한 오류 기록 후 계속 진행
  - Performance Smoke: 10,000개 파일 스캔 시 UI 무응답 없음 및 진행률 이벤트 스로틀링 확인
- **완료 조건 (DoD):**
  - 다양한 디렉터리 구조 정상 스캔 및 누락 없는 상태 기록
  - 심볼릭 링크/Junction/Path Traversal을 통한 Root 탈출 0건
  - `scan_sessions` / `file_metadata` 정상 저장 및 페이지네이션 조회

---

### Phase 3: Content Extractor

- **주요 작업:**
  1. `ExtractorRegistry` + 50MB/200KB/5s 타임아웃/`catch_unwind` 격리 가드
  2. `encoding.rs` (`UTF-8`, `UTF-16`, `CP949/EUC-KR` 자동 감지)
  3. `text.rs` (`.txt`, `.md`, `.csv`, `.ini`, `.html`, `.htm`)
  4. `source_code.rs` (`.c`, `.h`, `.cpp`, `.hpp`, `.rs`, `.py`, `.json`, `.xml`, `.yaml`, `.yml`)
  5. `office_zip.rs` (ZIP bomb 가드) + `docx.rs`, `xlsx.rs`, `pptx.rs`
  6. `pdf.rs` (페이지 상한, `NO_TEXT`, `ENCRYPTED`, 패닉 격리)
  7. `extraction_cache` 연동 및 `rayon` 제한 병렬 처리 + 취소 지원
- **필수 테스트:**
  - Fixture Unit: **20개 지원 확장자 각각** 정상 텍스트 추출 검증(한글/영문 포함)
  - Negative: 손상된 PDF/DOCX/XLSX/PPTX, 0바이트 파일, 바이너리를 `.txt`로 위장한 파일, CP949 텍스트, 암호화 PDF, 스캔(이미지 전용) PDF, 대용량(>50MB), 미지원 확장자(`.dat`, `.png`), ZIP bomb 모의 파일
  - Resilience: 오류 파일이 섞여 있어도 전체 추출이 중단되지 않고 완료
- **완료 조건 (DoD):**
  - 20개 확장자 전체 Fixture 통과
  - 손상/암호화/미지원/과대 파일 상태 코드 정확 기록
  - 재실행 시 `extraction_cache` 히트로 파싱 시간 단축 확인

---

### Phase 4: Classification Engine (Local-First)

- **주요 작업:**
  1. `tokenizer.rs` (NFC 정규화, camelCase/snake_case, 한글 조사 스트리핑/2-gram, 불용어)
  2. `taxonomy.rs` (내장 `taxonomy.default.json` 및 사용자 확장 로딩)
  3. `tfidf.rs`, `similarity.rs` (Same-Stem 강결합, 코사인 유사도, $N>2000$ Inverted Index, 응집도 점검)
  4. `confidence.rs` (가중 점수, `High`/`Medium`/`Low`/`UNCLASSIFIED`, `evidence_json`)
  5. `ai_provider.rs` Trait 및 `NullProvider` 골격
- **필수 테스트:**
  - Golden Corpus Test: 영문/한글/혼용 문서·코드·단독 파일·무관 파일(`unknown_file.dat`)으로 구성된 고정 테스트셋
  - Determinism: 동일 입력 10회 반복 실행 시 100% 동일한 분류 결과·순서
  - Guard: 단일 약한 키워드 오분류 방지, 확장자만으로 과신하지 않음, 근거 JSON 필수 포함
  - Performance: 5,000개 항목 유사도 계산 타임아웃/메모리 폭주 없음
- **완료 조건 (DoD):**
  - 외부 네트워크 없이 로컬 분류 완료
  - 모든 결과에 신뢰도 등급·점수·분류 근거(`evidence_json`) 기록
  - 불확실/저신뢰도 항목 `00. Resources` 대상 판별 확인

---

### Phase 5: Grouping & Organization Planning

- **주요 작업:**
  1. `grouping.rs` (단일 소속 보장, `Low` 제외, 최소 2개 항목 규칙, Singleton 강등, 원자 폴더 1개 계산)
  2. `naming.rs` (`00. Resources`, `01. Topic`, Windows 금지 문자/예약어/trailing dot/대소문자 충돌 방지, 재실행 `Incremental` 번호 유지)
  3. `planning.rs` (`OrganizationPlan`, `plan_hash`, `REMOVE_EMPTY_DIR` 제안, 사용자 오버라이드 재계산, `ApprovedPlan` 타입 전환 검증)
  4. SQLite `organization_plans` / `plan_items` 영속화
- **필수 테스트:**
  - Unit: 항목 1개 그룹 강등, `Medium` 정책 2종(`topic_with_warning` / `keep_in_resources`), 오버라이드로 2개→1개 축소 시 자동 해체
  - Unit: 폴더명 Windows 금지 문자(`< > : " / \ | ? *`), `CON`/`NUL`/`LPT1`, `report.`/`report `, 대소문자 충돌(`Reports` vs `reports`), 100개 이상 주제 번호 자릿수
  - Invariant: 동일 항목 중복 배정 0건, 부모 폴더-자식 파일 중복 이동 0건, 계획 생성 전후 원본 디렉터리 스냅샷(파일 목록·크기·mtime·해시) 100% 불변
- **완료 조건 (DoD):**
  - 모든 계획 불변식(중복 없음, 최소 2개, 무변경) 테스트 통과
  - `plan_hash` 기반 무결성 검증 동작

---

### Phase 6: Preview UI (Read-Only)

- **주요 작업:**
  1. `AnalysisPage` (요약, 신뢰도 필터, 분류 근거 드로어)
  2. `PreviewPage` (**다크 듀얼 패널 탐색기 스타일** `BeforeAfterView`, `TopicGroupList`, 가상화 `FileMoveList`, 경고/오류 배너, `ko-KR` 기본 + `en-US` 로컬 번들 i18n)
  3. Preview 중 사용자 오버라이드(항목 제외, 다른 주제로 이동, `00. Resources/` 재분류 토글, 빈 폴더 삭제 토글) → Backend 재계산
  4. 명시적 승인 대화상자 (`Approve & Organize`, 대상 폴더·이동 건수·경고 재확인)
- **필수 테스트:**
  - Frontend: 컴포넌트 렌더링, 가상화 대용량 목록(10,000건 스크롤), 필터/오버라이드 상태 동기화, 오류 메시지 표시
  - Integration: 전체 Scan → Analyze → Preview → Override 플로우 완료 후 원본 디렉터리 **변경 0건** 확인
- **완료 조건 (DoD):**
  - 사용자가 이동 예정 결과·근거·`00. Resources` 잔류 항목·경고를 명확히 확인 및 수정 가능
  - 승인 전 파일 시스템 쓰기 호출 0건

---

### Phase 7: Safe File Operations & Transaction Journal

- **주요 작업:**
  1. `platform::hash.rs` (BLAKE3 스트리밍, 부분 지문, `IntegrityMode`)
  2. `transaction/journal.rs` (Append-only NDJSON, `fsync`, torn-write 방어 파서)
  3. `transaction/executor.rs` (Pre-flight, `PlanStale` 검사, 디스크 여유 공간 체크, 동일 볼륨 `rename` + 교차 볼륨 `copy→fsync→verify→rename→delete`, 충돌 `AUTO_RENAME`, 읽기 전용 속성 복원, 잠금 재시도, 안전 지점 취소)
  4. `transactions` / `transaction_items` SQLite 기록 및 실행 진행률/취소 UI 연동
- **필수 테스트 (Master Prompt §13.2 핵심 시나리오):**
  - 정상 정리, 빈 폴더, 단일 파일, 동일 파일명(대소문자 충돌 포함), 대용량 파일
  - 읽기 전용 파일, 권한 부족, 잠긴 파일(공유 위반 모의)
  - `PlanStale`(Preview 후 원본 수정됨) 차단
  - Mock `FileSystem`: 교차 볼륨 이동(`copy→verify→delete` + 해시 불일치 시 원본 보존), 디스크 공간 부족(`DiskFull` 사전/중간 차단), 실행 중 취소(안전 지점 중단 + 임시 파일 정리)
  - 보안: 조작된 `plan_hash` 또는 Root 밖 경로 주입 시 즉시 거부
- **완료 조건 (DoD):**
  - 미승인 실행 불가(`ApprovedPlan` 강제)
  - 어떤 오류·취소 상황에서도 **원본 파일 유실 0건** 및 **덮어쓰기 0건**
  - 모든 실행 결과가 외부 Journal 및 SQLite에 완전 기록

---

### Phase 8: Undo, Rollback & Interrupted Operation Recovery

- **주요 작업:**
  1. `transaction/rollback.rs` (실행 실패/취소 트랜잭션 역순 복원)
  2. `transaction/undo.rs` (LIFO 검사, 사전 점검 `check_undo_eligibility`, 충돌 정책 `Abort`/`SkipConflicts`/`RenameOnConflict`, 빈 디렉터리 복원/정리, Undo 자체 트랜잭션 기록)
  3. `transaction/recovery.rs` (앱 시작 시 미종료 Journal 스캔 + 복구 결정표 판정 + UI 복구 배너/모달)
  4. `HistoryPage` (트랜잭션 목록, 상세 이동 내역, Undo 대화상자)
- **필수 테스트:**
  - 정상 Undo: 정리 전 파일 트리·해시 **100% 동일 복원** (생성된 빈 주제 폴더 제거, 삭제했던 빈 원본 폴더 복원 포함)
  - Undo 충돌: 대상 파일 누락, 원본 경로에 새 파일 생성됨(덮어쓰지 않고 감지), 이동 후 파일 수정됨(해시 불일치 감지), LIFO 위반(Tx1 vs Tx2)
  - Crash Injection: `INTENT_LOGGED` 직후, `COPYING` 중, `COPIED_VERIFIED` 직후, `ITEM_DONE` 직후, NDJSON 마지막 줄 절단(torn write) 각각에서 재시작 복구 판정 및 데이터 무손실 검증
- **완료 조건 (DoD):**
  - 정상/충돌/크래시 모든 시나리오에서 안전한 복구 및 덮어쓰기 0건 확인
  - 비정상 종료 후 재실행 시 자동 복구 안내 노출 확인

---

### Phase 9: Commercial UI, Product Quality & Offline Packaging

- **주요 작업:**
  1. UI/UX 고도화 (다크 듀얼 패널 탐색기 완성도 향상 및 라이트/시스템 테마 전환, 키보드 접근성)
  2. 다국어(i18n: `ko-KR` 기본 / `en-US` 로컬 번들 검수 및 문구 보완)
  3. 대용량 성능 프로파일링 및 최적화 (스캔·추출·가상 스크롤·메모리)
  4. 설정 관리 고도화 (커스텀 Taxonomy JSON 편집/가져오기, 제외 패턴, 무결성 모드 `balanced`/`paranoid`, `00. Resources/` 재분류 포함 기본 ON 옵션)
  5. 오류 메시지·로그 진단 내보내기(민감 정보 마스킹)
  6. Windows 인스톨러(NSIS/WiX), 아이콘, 버전 관리, **WebView2 미설치 PC 대상 인터넷 연결 다운로드 안내 메시지(AMB-08 확정)** 적용, Code Signing 준비, `docs/user_manual.md` 작성
- **필수 테스트 (Master Prompt §20.7 오프라인 수용 기준 포함):**
  1. 개발 도구가 없는 클린 Windows 10/11 환경에 설치
  2. 모든 네트워크 연결 차단 후 재부팅
  3. FolderPilot 실행 → 폴더 선택 → 스캔 → 추출 → 로컬 분류 → Preview → 실행 → 이력 확인 → Undo 전 과정 정상 동작 검증
  4. 설치/제거 및 앱 데이터 경로 정상 관리 확인
- **완료 조건 (DoD):**
  - 오프라인 재부팅 시나리오 14단계 100% 통과
  - 릴리스 빌드 인스톨러 생성 및 설치/제거 검증 완료

---

### Phase 10: Optional AI Integration (기본 기능 안정화 이후)

- **주요 작업:**
  1. `AiClassifierProvider` 구현체(Local LLM 어댑터 및 선택적 External AI API 어댑터)
  2. 기본 OFF 및 외부 전송 시 명시적 사용자 동의 UX(전송 대상 데이터 미리보기)
  3. Semantic Similarity / Embedding 보조 분류 및 자연어 폴더명 제안
  4. 오프라인/장애 시 자동으로 Local Engine 폴백
- **필수 테스트:**
  - 동의 미체크 시 네트워크 송신 0바이트 검증
  - 오프라인/API 오류 시 정상적으로 로컬 분류 결과 유지
- **완료 조건 (DoD):**
  - AI 비활성 상태에서도 Phase 1~9 모든 기능에 회귀 0건
  - 명시적 동의 기반 AI 옵션 정상 작동
