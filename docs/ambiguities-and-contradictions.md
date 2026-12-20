# 기술적 모순, 모호한 부분 및 설계 쟁점 분석

- **문서 상태:** 확정 (사용자 결정 반영 완료 — 2026-12-20)
- **목적:** [Master Prompt FolderPilot.md](../Master%20Prompt%20FolderPilot.md) 내부의 기술적 모순, 미정의 동작, Windows/Rust 구현 시 발생하는 현실적 제약을 식별하고 권장 해결안을 제시한다.

---

## 1. 요약 매트릭스

| ID | 심각도 | 주제 | 영향 범위 | 결정 필요 |
|---|---|---|---|---|
| AMB-01 | **Critical** | `00. Resources` 초기 수집: 폴더 해체 vs 폴더 단위 이동, 물리적 2단계 이동 모순 | Planner, Transaction, Undo | 확정 (ADR-01) |
| AMB-02 | **High** | 이미 정리된 폴더 재실행(Idempotency) 정책 부재 | Scanner, Planner, Naming | 확정 (ADR-02+) |
| AMB-03 | **High** | 파일 이동 후 남는 빈 디렉터리 처리 정책 부재 | Organizer, Transaction, Undo | 확정 (ADR-03) |
| AMB-04 | **High** | 교차 볼륨 이동 및 전원 차단 시 "완전 원자성" 보장 한계 | Transaction, Platform | 확정 (설계 해결) |
| AMB-05 | **Medium** | BLAKE3 무결성 검증 범위 vs 대용량 성능 목표 긴장 | Transaction, Performance | 확정 (`balanced`) |
| AMB-06 | **High** | 분류 알고리즘 방식, `Medium` 신뢰도 기본 동작, 다국어/폴더명 생성 규칙 미정의 | Classifier, Grouping | 확정 (ADR-06) |
| AMB-07 | **Low** | 문서 내 파일명·모듈 구조 불일치 및 `storage` 위치 | Repo, Workspace | 확정 |
| AMB-08 | **Medium** | 오프라인 우선 요구사항과 Tauri WebView2 기본 배포 전략 충돌 | Packaging, Security | 확정 (안내 메시지) |
| AMB-09 | **Medium** | 추출 파일 형식 경계(크기·타임아웃·인코딩·암호화·스캔 PDF·확장자 수) | Extractor | 확정 (기본값) |
| AMB-10 | **Medium** | 개발 Phase 순서에서 SQLite·보안 가드·저널의 선행 의존성 누락 | Development Plan | 확정 |
| AMB-11 | **Medium** | Undo vs Rollback 용어 혼재 및 연속 트랜잭션(Tx1→Tx2) Undo 정책 | Recovery, History | 확정 (`LIFO 강제`) |
| AMB-12 | **Low** | 프런트엔드 상태 관리·가상화·IPC 이벤트 폭주 방지 기준 미정의 | Frontend, Tauri IPC | 확정 |
| AMB-13 | **Medium** | Tokio 비동기 런타임과 블로킹 I/O·CPU 작업의 혼재 위험 | Core, Runtime | 확정 |
| AMB-14 | **Low** | `sample.png` 레이아웃 참조와 §3.2 와이어프레임 차이, 기본 UI 언어 | UI/UX | 확정 (ADR-14) |
| AMB-15 | **Low** | 상용 배포 시 Rust 의존 크레이트 라이선스(GPL/AGPL 회피) 및 PDF 파서 안정성 | Dependencies | 확정 |

---

## 2. Critical / High 쟁점 상세 분석

### AMB-01 [Critical]: `00. Resources` 초기 수집 규칙의 내부 모순

- **원문 충돌 지점:**
  - §6.3: "기존 폴더 구조를 해체하고 모든 기존 파일 및 폴더를 `00. Resources/` 아래에 모으는 것이 기본 정리 방식이다. ... 초기 수집 작업도 Transaction으로 기록한다."
  - §6.3: "폴더를 이동하는 경우 해당 폴더 내부의 파일은 별도의 이동 대상으로 중복 처리하지 않는다."
  - §6.6 예시: `Root/linux_driver.c`, `Root/linux_driver.h`가 `00. Resources/`를 거치지 않고 `01. Embedded Linux/`로 직접 배치되고, 미분류/단독 파일만 `00. Resources/`에 남는다.
  - §1.2, §5.4: 사용자 승인 전 파일 시스템 변경 금지.
- **문제점:**
  1. **논리 모순:** 기존 폴더를 해체하여 내부 파일을 주제별로 모아야 하는데, 동시에 "폴더 단위로 이동해 내부 파일을 건드리지 않는다"면 혼합 폴더(`Downloads/`, `자료모음/`) 안의 파일들이 주제별로 정리되지 못한다. 반대로 소스 프로젝트 폴더(`my-rust-app/`, `.git/`)를 해체하면 **프로젝트가 완전히 파손**된다.
  2. **2단계 물리 이동 위험:** 실제로 `00. Resources/`로 한 번 다 옮긴 뒤 다시 `01. Topic/`으로 옮기면 I/O가 2배, 실패/중단 지점이 2배로 증가하고, Undo 시 원래 경로로 되돌리는 추적이 복잡해진다.
  3. **시점 모순:** "초기 수집을 하고 수집된 항목을 분석"을 물리적 작업으로 구현하면 Preview 전 파일 시스템 변경 금지 원칙(§5.4)을 위반한다.
- **권장 해결안 (ADR-01):**
  1. **논리적 스테이징 + 단일 홉(Single-Hop) 물리 이동:** 스캔/분석/그룹핑 단계에서는 메모리 및 DB상에서만 논리적으로 수집·분류하고, 사용자 승인 후 **원본 경로 → 최종 경로(`00. Resources/...` 또는 `01. Topic/...`)로 1회만 이동**한다.
  2. **이동 단위(Move Unit) 3종 모드 지원 (기본값: `SmartUnit`):**
     - `SmartUnit` (권장 기본): 코드 저장소·프로젝트 마커(`.git`, `Cargo.toml`, `package.json`, `.sln`, `CMakeLists.txt`, `pyproject.toml`, `Makefile` 등) 또는 실행 번들을 포함한 폴더는 **원자적 폴더 단위**로 유지하고, 일반 문서/다운로드 혼합 폴더는 **파일 단위로 전개(flatten)** 하여 분류한다. *(폴더를 원자 단위로 정하면 그 하위 파일은 분류·이동 큐에서 제외하여 중복을 원천 차단.)*
     - `PreserveFolders`: 최상위 기존 폴더를 해체하지 않고 폴더 단위로만 분류/이동.
     - `FlattenAll`: 모든 하위 폴더의 파일을 평탄화(단, 보호 마커 폴더 제외 경고 표시).
  - **확정 사항 (2026-12-20):** **단일 홉(Single-Hop) 물리 이동 + `SmartUnit` 이동 단위**를 기본값으로 적용한다. (`PreserveFolders`, `FlattenAll`은 선택 옵션으로 유지)

---

### AMB-02 [High]: 이미 정리된 폴더 재실행(Idempotency) 정책 부재

- **문제점:** 한 번 정리되어 `00. Resources/`, `01. Embedded Linux/`, `02. Reports/`가 생성된 폴더에 사용자가 새 파일을 넣고 다시 FolderPilot을 실행하면 어떻게 동작해야 하는지 명세가 없다.
  - 기존 `01. Embedded Linux/`를 일반 폴더로 간주해 해체·재분류할지?
  - 기존 번호를 유지하고 새 주제만 `03. ...`으로 추가할지?
  - 관리 폴더 내부에 새 파일만 편입할지?
- **확정 결정 (ADR-02, 2026-12-20):**
  - 재실행 시 기존 `^\d{2,}\.\s+.+$` 관리 폴더를 자동 감지하여 Preview에 두 가지 모드를 제시한다:
    - **Incremental(기본):** 새로 유입된 비관리 항목만 분석해 기존 주제에 편입(기존 폴더 구조·번호 유지)하거나 새 번호(`max + 1`)로 폴더 생성.
    - **확정 추가 정책:** `00. Resources/` 내부 항목의 재분류 후보 포함 옵션을 **기본 설정 ON**(`organizer.reclassify_resources_on_rerun = true`)으로 제공한다. 사용자가 설정 화면 또는 스캔/Preview 옵션에서 끌 수 있다.
    - **Full Re-organize:** 기존 관리 폴더(`01. ...`, `02. ...` 등)까지 포함해 전체 재분석(별도 경고 표시).

---

### AMB-03 [High]: 빈 디렉터리 처리 및 Undo 시 복구 규정 부재

- **문제점:** `Root/old_a/sub/file.pdf`를 `01. Topic/file.pdf`로 이동하면 `old_a/sub/`가 비게 된다. 이를 삭제할지 유지할지, 삭제 시 Undo에서 복구할지 정의되어 있지 않다.
- **권장 해결안 (ADR-03):**
  - 기본 정책: 이동으로 인해 **새로 완전히 비게 된 디렉터리만** 깊은 순서(bottom-up)로 삭제 대상으로 제안(Preview에 명시, 기본 체크 ON, 사용자 해제 가능).
  - 원래부터 비어 있던 디렉터리는 기본 유지.
  - 삭제한 빈 디렉터리도 `transaction_items`에 `op_type = 'REMOVE_EMPTY_DIR'`로 기록하여 Undo 시 `CREATE_DIR`로 복원한다. *(단, 숨김 파일 `desktop.ini`, `Thumbs.db` 등만 남은 경우 비어 있지 않은 것으로 간주해 함부로 삭제하지 않는다.)*

---

### AMB-04 [High]: 교차 볼륨 이동 및 전원 차단 시 원자성 한계

- **원문:** §5.5(트랜잭션), §5.6(교차 볼륨, 전원 차단), §13.2 #12~14.
- **현실적 제약:**
  - OS 파일 시스템에는 다수 파일의 일괄 `commit/rollback` 원자성이 존재하지 않는다.
  - 동일 Root 내부라도 NTFS **Volume Mount Point**가 하위에 마운트되어 있으면 교차 볼륨(`ERROR_NOT_SAME_DEVICE`)이 발생할 수 있다. (단, 기본 보안 정책은 Reparse Point 미추적이므로 일반 상황에서는 동일 볼륨이다.)
  - 교차 볼륨에서는 `rename`이 불가능하므로 `copy → fsync → hash 검증 → delete`가 필요하며, 복사 직후 삭제 전 전원 차단 시 **원본과 대상이 둘 다 존재**하는 상태가 정상적인 크래시 경계가 된다.
- **권장 해결안:**
  - "전부 원자적"이라고 가정하지 않고 **Crash-Safe, Recoverable State Machine**으로 설계한다([transaction-and-recovery.md](./transaction-and-recovery.md) 참조).
  - SQLite와 별도로 Root 밖 앱 데이터 디렉터리에 Append-only **Transaction Journal(NDJSON, 항목별 fsync)** 을 이중 기록한다.

---

### AMB-06 [High]: 분류 알고리즘 구체화, `Medium` 신뢰도 정책, 다국어/폴더명

- **원문 충돌 지점:**
  - §6.6 규칙 3: "분류 신뢰도가 낮은 항목은 `00. Resources`에 남긴다."
  - §7.2 표: `High`(자동 분류 후보), `Medium`(Preview에서 확인), `Low`(Resources에 유지).
- **미정의 사항:**
  1. `Medium` 신뢰도 항목이 Preview 초기 상태에서 주제 폴더에 **체크됨(포함)** 인지 **해제됨(`00. Resources` 유지)** 인지 불명확.
  2. 사전 정의 키워드 택소노미 vs 비지도 클러스터링 중 어떤 방식을 기본으로 할지 불명확.
  3. 최소 2개 항목 조건을 평가할 때 `Low` 항목이나 사용자가 Preview에서 체크 해제한 항목을 포함할지 여부.
  4. **한국어·영어 혼용** 문서/파일명(`회로설계_v2.pdf`, `임베디드리눅스_드라이버.md`)을 인터넷/외부 모델 없이 어떻게 토큰화할지 미정의.
  5. LLM 없이 자연스러운 주제 폴더명(`01. Embedded Linux`, `02. Reports`)을 생성하는 규칙 미정의.
- **권장 해결안 (ADR-06):**
  1. **하이브리드 로컬 분류기:** 내장 도메인 사전(Seed Taxonomy, 사용자가 설정/JSON으로 확장 가능) + TF-IDF·코사인 유사도 기반 비지도 클러스터링을 결합한다.
  2. **`Medium` 기본 동작:** Preview에서 **주제 폴더에 사전 배치하되 경고 배지("검토 필요")를 표시**한다. *(보수적 모드 설정 시 `00. Resources` 유지로 전환 가능.)*
  3. **최소 2개 조건 적용 시점:** `Low` 제외 및 사용자 오버라이드 반영 **이후** 최종 그룹 크기가 `< 2`이면 해당 그룹을 해체하고 남은 항목을 `00. Resources`로 강등한다.
  4. **오프라인 한/영 토크나이저:** CamelCase/snake_case/kebab-case 분리 + ASCII 소문자화 + 한글 음절 어절/문자 n-gram(2~3gram) 및 간단한 한국어 조사 스트리핑 테이블(내장)을 사용한다.

---

## 3. Medium / Low 쟁점 상세 분석

### AMB-05 [Medium]: BLAKE3 해시 계산 시점 vs 대용량 성능

- **긴장 관계:** §5.5·§5.6은 이동 전후 무결성 검증을 요구, §11은 필요 시에만 해시 계산 및 캐싱을 요구.
- **권장 해결안:**
  - **동일 볼륨 Rename:** 파일 본문 블록이 이동하지 않으므로 기본 모드에서는 이동 전 `size + mtime + file_id` 확인 및 (옵션) **부분 지문(헤더/미들/테일) 또는 전체 BLAKE3**을 수행. 100MB 이상 대용량 파일의 전체 해시는 기본 설정 `balanced`에서 백그라운드 캐시 활용, `paranoid` 모드에서는 이동 전후 전체 BLAKE3 강제.
  - **교차 볼륨 Copy+Verify+Delete:** 파일 크기와 무관하게 **항상 복사본 전체 BLAKE3 검증 통과 후에만 원본 삭제**.
  - **Undo 전 검증:** Baseline 해시가 있으면 비교하고, 없으면 `size + mtime`으로 빠른 변경 감지 후 불일치 시 경고.

### AMB-07 [Low]: 문서 내 파일명 및 모듈 구조 불일치

- §4.2 예시는 `master_prompt.md`를 표기하나 실제 파일명은 `Master Prompt FolderPilot.md`이다.
- §4.2는 `folderpilot-core/src/storage/`에 SQLite를 배치한다. Tauri와 무관하게 순수 Rust에서 쓰려면 `rusqlite`의 `bundled` feature를 사용해 오프라인·무설치 배포가 가능하도록 구성해야 한다.

### AMB-08 [Medium]: 오프라인 우선(§20.5)과 Tauri WebView2 기본 설정 충돌

- Tauri 2.x의 기본 Windows 인스톨러 설정(`downloadBootstrapper`)은 대상 PC에 WebView2가 없으면 **인터넷에서 다운로드**하므로, 완전 오프라인 설치 요구사항(§20.5, §20.8)을 위반할 수 있다.
- **확정 결정 (ADR-08, 2026-12-20):** WebView2 Runtime이 이미 설치된 Windows 10/11 환경에서는 완전 오프라인으로 동작한다. **WebView2 Runtime이 설치되지 않은 PC**의 경우, 인스톨러(및 실행/복구 절차)에서 **"WebView2 Runtime이 설치되어 있지 않습니다. 다운로드를 위해 인터넷에 연결한 뒤 다시 시도해 주세요."** 와 같은 명확한 안내 메시지를 표시하도록 구성한다(`downloadBootstrapper` 기반 안내 강화 또는 향후 필요 시 `offlineInstaller` 옵션 검토).

### AMB-09 [Medium]: 콘텐츠 추출 경계값 및 특수 파일 처리

- §6.4 표의 행은 17개이나 실제 확장자는 **20개**(`.cpp/.hpp`, `.yaml/.yml`, `.html/.htm` 묶음).
- **확정 필요한 기본 안전 한도(초안):**
  - 파일당 최대 추출 대상 크기: 50MB (초과 시 `SKIPPED_TOO_LARGE`로 메타데이터 기반 분류)
  - 파일당 최대 추출 텍스트: 앞부분 200KB (또는 약 50,000자)
  - 파일당 파싱 타임아웃: 5초 (초과 시 `EXTRACTION_TIMEOUT`)
  - PDF 최대 처리 페이지: 초기 50페이지 (전체 페이지 메타데이터는 기록)
  - 텍스트 인코딩: UTF-8/UTF-16 BOM 우선 + `encoding_rs` + `chardetng`로 한국어 `CP949/EUC-KR` 자동 감지
  - 스캔된 이미지 PDF(텍스트 0자): `EXTRACTION_NO_TEXT` 상태로 분류하고 파일명/메타데이터 분류로 폴백(최대 신뢰도 상한 `Medium`)
  - 암호화 문서(`.pdf`, `.docx`, `.xlsx`, `.pptx`): `EXTRACTION_ENCRYPTED` 상태 기록, 크래시 없이 건너뜀
  - ZIP 폭탄(압축 해제 크기 과다) 방지: `.docx/.xlsx/.pptx` 내부 XML 스트림 해제 크기 상한 적용

### AMB-10 [Medium]: 개발 단계 순서 및 선행 의존성 보완

- Master Prompt §12는 SQLite Storage·Path Security Guard·Logging을 별도 초기 Phase로 분리하지 않았고, Phase 7에 와서야 안전 이동을 다룬다.
- **권장 보완:** Phase 1에 **Workspace + `tracing` + 공통 Error + SQLite 마이그레이션 골격**을, Phase 2에 **Path Security Guard(`RootGuard`)** 를 포함하여 이후 모든 모듈이 보안 경계와 DB 인터페이스를 재사용하도록 한다. *(기존 10개 Phase 번호는 그대로 유지하되 내부 태스크를 정교화)*

### AMB-11 [Medium]: Rollback vs Undo 구분 및 연속 트랜잭션 정책

- **Rollback:** 실행 중(`EXECUTING`) 실패·취소·크래시 복구 시 미완료 트랜잭션의 기수행 작업을 원복.
- **Undo:** 이미 완료(`COMPLETED`)된 트랜잭션을 사용자의 명시적 요청으로 원복.
- **연속 실행(Tx1 → Tx2):** Tx2가 Tx1이 옮긴 파일을 다시 옮겼다면, Tx1을 바로 Undo할 경우 경로 불일치가 발생한다. **기본 정책으로 Root별 LIFO(최신 완료 트랜잭션부터 Undo 가능)** 를 강제하고, 이전 트랜잭션은 "후속 작업이 존재함" 경고로 잠근다. *(고급 옵션으로 개별 파일 충돌 검사 기반 부분 Undo 허용 가능.)*

### AMB-12 [Low]: 프런트엔드 상태·가상화 및 IPC 진행률 스로틀링

- 대량 파일(10,000~100,000건) 처리 시:
  - Backend가 파일마다 Tauri Event를 쏘면 WebView 직렬화 병목이 발생하므로 **최소 100ms 간격 또는 1% 단위 배치 스로틀링**을 강제한다.
  - Frontend 목록·트리는 가상화(`@tanstack/react-virtual`)를 도입하고, 전체 목록을 단일 IPC로 일괄 전송하지 말고 페이지네이션/스트리밍 API를 지원한다.

### AMB-13 [Medium]: Tokio 런타임과 블로킹 작업 분리

- `walkdir`, `rusqlite`, `std::fs`, PDF/ZIP 파싱, BLAKE3 해싱은 블로킹 또는 CPU 집약 작업이다. Tokio async worker에서 직접 실행하면 IPC 응답과 취소 요청 처리가 멈춘다.
- **설계 원칙:** Core 엔진의 I/O·파싱은 동기 Rust + 제한된 병렬 워커(`rayon` 또는 `Semaphore` + `tokio::task::spawn_blocking`)로 격리하고, Tokio는 작업 오케스트레이션·취소 토큰(`CancellationToken`)·진행률 채널 전달만 담당한다.

### AMB-14 [Low]: `sample.png` UI 참조 및 기본 언어

- 루트의 `sample.png`는 다크 테마 듀얼 패널 파일 탐색기 스크린샷(체코어 UI)이다.
- **확정 결정 (ADR-14, 2026-12-20):** **`sample.png` 기반 다크 테마 + 좌측 내비게이션 사이드바 + 우측 듀얼 패널 탐색기(Before/After 비교 및 폴더/파일 탐색)** 레이아웃을 기본 UI 방향으로 적용한다. 기본 언어는 **`ko-KR`**, 보조 언어는 **`en-US` (로컬 번들 i18n)** 로 제공한다. *(라이트/시스템 테마 전환은 선택 옵션으로 유지)*

### AMB-15 [Low]: 의존 크레이트 라이선스 및 PDF 파서 패닉 위험

- 상용 확장 가능성(§19)을 고려하여 모든 Rust/npm 의존성 도입 시 라이선스를 점검한다(`cargo-deny` 권장).
- 순수 Rust PDF 파서는 비표준·손상 PDF에서 패닉(`panic!`)이 발생할 수 있으므로, 추출기 호출 경계에 `std::panic::catch_unwind` 격리(또는 장기적으로 별도 워커 프로세스 격리)를 적용한다.

---

## 4. 확정된 의사결정 요약 (2026-12-20)

| 우선순위 | ID | 확정 내용 | 상태 |
|---|---|---|---|
| 1 | AMB-01 (ADR-01) | **논리적 스테이징 + 단일 홉 이동 + `SmartUnit`** 기본 적용 | 확정 |
| 2 | AMB-02 (ADR-02) | **`Incremental`** 기본 적용 + **`00. Resources/` 내부 항목 재분류 후보 포함 기본 ON 옵션 제공** | 확정 |
| 3 | AMB-03 (ADR-03) | 이동 후 새로 완전히 비게 된 디렉터리를 Preview 확인 하에 삭제(Undo 시 복원, `desktop.ini`/`Thumbs.db` 잔류 시 유지) | 확정 |
| 4 | AMB-06 (ADR-06) | 하이브리드 로컬 분류기 + **`Medium` 신뢰도는 주제 폴더 배치 + 경고 배지("검토 필요")** + 최소 2개 규칙은 최종 그룹 기준 적용 + 오프라인 한/영 토크나이저 | 확정 |
| 5 | AMB-05 | **`balanced`** 기본 적용(동일 볼륨 rename: 메타+`file_id`, 교차 볼륨: 항상 전체 BLAKE3 검증) | 확정 |
| 6 | AMB-08 | WebView2 Runtime 미설치 PC 대상 **다운로드를 위한 인터넷 연결 안내 메시지 표시** 추가 | 확정 |
| 7 | AMB-11 | 연속 트랜잭션 Undo 시 **Root별 `LIFO 강제`** 기본 적용 | 확정 |
| 8 | AMB-14 (ADR-14) | **다크 듀얼 패널 탐색기 UI**(`sample.png` 방향성) 적용 및 **`ko-KR` 기본 + `en-US` i18n** | 확정 |
