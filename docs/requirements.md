# FolderPilot 전체 요구사항 분석서

- **문서 상태:** 확정 (사용자 결정 반영 — 2026-12-20)
- **근거 문서:** [Master Prompt FolderPilot.md](../Master%20Prompt%20FolderPilot.md)
- **작성 목적:** 구현 착수 전 기능·비기능·보안·오프라인·운영 요구사항을 구조화하고 추적성(ID)을 확보한다.

---

## 1. 제품 개요 및 핵심 원칙

FolderPilot은 사용자가 지정한 Root Directory 내부의 파일과 하위 폴더를 분석하고, 파일명·디렉터리 구조·내부 콘텐츠를 종합하여 주제별로 자동 분류·정리하는 **Windows 10/11 (64-bit) 오프라인 우선 데스크톱 애플리케이션**이다.

### 1.1 핵심 우선순위 (Master Prompt §5.3, §19)

상충하는 설계 선택이 발생할 경우 다음 우선순위를 따른다.

1. **데이터 무결성 (Data Integrity)** — 원본 데이터 손실 금지
2. **아키텍처 품질 (Architecture Quality)** — `folderpilot-core`의 완전한 독립성
3. **안전한 파일 작업 (Safe File Operations)** — 승인·트랜잭션·경로 경계 강제
4. **복구 및 실행 취소 (Recovery & Undo)** — Journal 기반의 결정론적 복원
5. **분류 정확도 (Classification Accuracy)** — 로컬 기반 설명 가능한 분류
6. **애플리케이션 안정성 (Application Stability)** — 개별 파일 오류가 전체 작업을 중단시키지 않음
7. **UI/UX 품질** — 대용량 목록 처리, 전후 비교, 취소 지원
8. **성능 (Performance)** — 무결성을 해치지 않는 범위의 캐싱·병렬 처리
9. **선택적 AI 확장 (Optional AI)** — 기본 기능 안정화 이후 단계

### 1.2 핵심 동작 파이프라인

```text
Root Directory 선택
  → 디렉터리 스캔 및 메타데이터 수집 (Read-Only)
  → 콘텐츠 추출 (Read-Only, 오류 격리)
  → 로컬 주제 분류 및 신뢰도 산정 (Read-Only)
  → 주제 그룹핑 및 정리 계획(Plan) 수립 (Read-Only)
  → 미리보기 / Dry Run (Read-Only)
  → 사용자 명시적 승인 (Approval Gate)
  → 트랜잭션 저널 기록 + 안전한 파일 이동 실행
  → 이력 저장 (SQLite + Journal)
  → Undo / Crash Recovery 지원
```

> **불변 원칙:** 사용자 승인 전까지 원본 파일 시스템에 어떠한 쓰기·이동·삭제·폴더 생성도 수행하지 않는다.

---

## 2. 기능 요구사항 (Functional Requirements)

| ID | 영역 | 요구사항 | 우선순위 | 근거 |
|---|---|---|---|---|
| REQ-F-001 | 디렉터리 선택 | 사용자는 정리 대상 Root Directory를 선택할 수 있어야 하며, Root 자체는 유지하고 내부 항목만 정리한다. | P0 | §6.1 |
| REQ-F-002 | 디렉터리 스캔 | Root 하위의 모든 폴더·파일을 재귀 탐색하고 경로, 파일명, 확장자, 크기, 타입, 생성/수정 시각, 깊이, 부모 디렉터리, (필요 시) 해시를 수집한다. | P0 | §6.2 |
| REQ-F-003 | 스캔 예외 처리 | 접근 불가 경로, 미지원 형식, 손상 파일, 심볼릭 링크, Windows Junction, 숨김/시스템 파일을 누락 없이 상태와 함께 기록한다. | P0 | §6.2, §5.6 |
| REQ-F-004 | 초기 수집(`00. Resources`) | 논리적 스테이징 후 승인 시 **단일 홉 이동** 및 **`SmartUnit`**(프로젝트 폴더 보존, 일반 폴더 전개)을 기본 적용한다. 기존 관리 폴더 감지 시 **`Incremental`** 재실행을 기본으로 하며, **`00. Resources/` 내부 항목의 재분류 후보 포함 옵션을 기본 ON**으로 제공한다. *(ADR-01, ADR-02 확정)* | P0 | §6.3, §6.6 |
| REQ-F-005 | 콘텐츠 추출 | 초기 지원 20개 확장자(`.pdf`, `.docx`, `.xlsx`, `.pptx`, `.txt`, `.md`, `.csv`, `.c`, `.h`, `.cpp`, `.hpp`, `.rs`, `.py`, `.json`, `.xml`, `.yaml`, `.yml`, `.ini`, `.html`, `.htm`)에서 내부 텍스트를 추출한다. | P0 | §6.4 |
| REQ-F-006 | 추출 오류 격리 | 미지원 형식은 메타데이터 기반으로만 처리하되 "콘텐츠 추출 불가" 상태를 기록한다. 특정 파일의 추출 실패가 전체 작업을 중단시키지 않아야 한다. | P0 | §6.4 |
| REQ-F-007 | 로컬 주제 분류 | 외부 AI 없이 파일명, 폴더명, 확장자, 문서 텍스트, 기술 키워드, 기존 디렉터리 구조, 항목 간 유사도를 결합하여 분류한다. | P0 | §6.5, §7.1 |
| REQ-F-008 | 신뢰도 및 근거 | 각 분류 결과에 신뢰도 등급(`High`/`Medium`/`Low`), 점수, 분류 근거(기여 특성·키워드)를 포함한다. 기준 임계값은 설정으로 조정 가능하다. | P0 | §7.2 |
| REQ-F-009 | 주제 그룹핑 | 관련 항목이 **2개 이상**일 때만 주제 폴더를 생성한다. 1개 이하 항목, 저신뢰도 항목, 불명확 항목은 `00. Resources`에 남긴다. 중복 배치와 부모-자식 중복 계산을 금지한다. | P0 | §6.6 |
| REQ-F-010 | 폴더 명명 규칙 | 기본 폴더는 `00. Resources`, 주제 폴더는 `01. Topic Name`, `02. Topic Name` 순차 번호를 사용한다. Windows 금지 문자 치환 및 이름 충돌 회피를 수행한다. | P0 | §6.7 |
| REQ-F-011 | 미리보기 (Dry Run) | 기존/변경 예정 디렉터리 트리, 이동 목록(원본→대상), 주제, 신뢰도, `00. Resources` 잔류 목록, 생성 예정 폴더, 이동 수, 오류/경고를 표시한다. 파일 시스템 변경 금지. | P0 | §6.8 |
| REQ-F-012 | 사용자 승인 기반 실행 | 사용자가 Preview에서 계획을 승인한 경우에만 실행한다. 실행 전 전체 작업 계획을 확정하고 Transaction Journal에 기록한다. | P0 | §5.4, §6.9 |
| REQ-F-013 | 파일 충돌 및 안전 이동 | 기존 파일을 임의 덮어쓰지 않고 안전한 대체 이름을 생성한다. 이동 전후 무결성을 검증한다. | P0 | §5.6 |
| REQ-F-014 | 트랜잭션 이력 | Transaction ID, 시작/완료 시각, 원본/대상 경로, 크기, 해시/무결성 정보, 상태, 성공 여부, 오류, Rollback 가능 여부를 SQLite와 Journal에 영속화한다. | P0 | §5.5, §9 |
| REQ-F-015 | Rollback 및 Undo | 추측 기반 재스캔이 아닌 Journal의 원본→대상 매핑을 근거로 복원한다. 대상 존재, 원본 충돌, 내용 변경, 이동 가능 여부를 사전 점검한다. 충돌 시 덮어쓰지 않고 오류를 보고한다. | P0 | §6.10 |
| REQ-F-016 | 중단 작업 복구 | 앱 비정상 종료·전원 차단 후 재시작 시 미완료 트랜잭션을 감지하고, 파일 시스템 실제 상태와 Journal을 대조해 복구 옵션을 제공한다. | P0 | §5.5, §12 P8 |
| REQ-F-017 | 백그라운드 실행 및 취소 | 스캔·추출·분류·계획·실행·Undo는 UI 스레드를 차단하지 않고 진행률 이벤트를 전달하며, 안전한 지점에서 취소할 수 있어야 한다. 취소 시 기완료/미완료 항목을 구분 기록한다. | P0 | §8.1~8.3 |
| REQ-F-018 | 설정 및 캐시 관리 | 신뢰도 임계값, 제외 패턴, 스캔 캐시, 메타데이터 캐시, 분류 결과를 로컬 SQLite에 저장한다. | P1 | §9, §11 |
| REQ-F-019 | 상용 UI 확장 | Tree View, 대용량 Table, Before/After 비교, 오류/경고 시각화, History Dashboard, Settings, 향후 다국어(i18n)·접근성·Drag & Drop·파일 미리보기 확장을 수용한다. | P1 | §2.1, §3 |
| REQ-F-020 | 선택적 AI 확장 인터페이스 | Local LLM, External AI API, Embedding/Semantic Similarity, 자연어 폴더명 생성을 플러그인형 인터페이스로 분리한다. 기본 비활성화이며 명시적 동의 없이 외부 전송 금지. | P2 | §7.3, §20.3 |

---

## 3. 비기능 요구사항 (Non-Functional Requirements)

| ID | 카테고리 | 요구사항 | 근거 |
|---|---|---|---|
| REQ-NF-001 | 아키텍처 독립성 | `folderpilot-core`는 Tauri, React, TypeScript, WebView에 일체 의존하지 않는 순수 Rust Library Crate여야 하며, CLI·타 OS·백그라운드 서비스로 재사용 가능하고 단독 테스트 가능해야 한다. | §5.1, §18 |
| REQ-NF-002 | 계층 책임 분리 | Tauri Command는 요청 수신, 입력 검증, Core 호출, 결과/상태/오류 전달만 수행하며 비즈니스 로직을 포함하지 않는다. | §5.2, §15 |
| REQ-NF-003 | **오프라인 우선 (필수)** | 설치 이후 인터넷 연결 없이 앱 시작부터 스캔·추출·분류·계획·미리보기·이동·트랜잭션·Undo·DB·설정까지 모든 핵심 기능이 동작해야 한다. CDN, 원격 JS/CSS/Font, 원격 API 의존을 금지한다. | §20.1~20.4, §20.8 |
| REQ-NF-004 | 독립 배포 | 대상 Windows PC에 Rust, Node.js, npm, pnpm 등 개발 도구가 없어야 한다. WebView2 Runtime 미설치 PC에서는 다운로드를 위해 인터넷 연결이 필요하다는 안내 메시지를 명확히 표시한다. *(AMB-08 확정)* | §20.5, §20.8 |
| REQ-NF-005 | 대상 플랫폼 | Windows 10 / Windows 11 (64-bit). *(Core는 향후 Linux/macOS 이식을 저해하지 않도록 OS 종속 코드를 `platform` 모듈로 격리한다.)* | 헤더, §5.1, §14 |
| REQ-NF-006 | 데이터 안전성 | 오류 시 데이터 손실을 방지하고, 읽기 전용·잠금·권한 부족·디스크 공간 부족·교차 볼륨·순환 링크·긴 경로 등의 예외 상황을 처리한다. | §5.6 |
| REQ-NF-007 | 성능 및 응답성 | 대용량 디렉터리 스캔, 비동기/병렬 콘텐츠 분석, 해시·추출 캐싱, 불필요한 재분석 방지를 지원하며 UI 응답성을 유지한다. | §11 |
| REQ-NF-008 | 관측 가능성 | `tracing` 기반 구조화 로깅(Timestamp, Level, Module, Operation ID, Transaction ID, Error Code, Message). 개인정보 및 문서 전문 로깅 금지. | §10.3 |
| REQ-NF-009 | 오류 처리 품질 | `thiserror`/`anyhow` 기반 도메인 오류 분류. `unwrap()` 남용 금지. 부분 실패 허용과 무결성 오류 시 즉시 중단 원칙을 구분한다. | §10.2, §15 |
| REQ-NF-010 | 품질 보증 | `cargo fmt`, `cargo clippy -D warnings`, `cargo test --workspace`, `pnpm lint`, `pnpm typecheck`, `pnpm build`, `cargo tauri build` 및 오프라인 재부팅 테스트를 통과해야 한다. | §13.3, §20.7 |
| REQ-NF-011 | 라이선스 적합성 | 상용 배포 가능성을 고려하여 Core 및 번들 의존성은 허용적 라이선스(MIT/Apache-2.0/BSD 등)를 우선 채택하고 Copyleft(GPL/AGPL) 의존을 배제한다. | §14, §19 |

---

## 4. 보안 요구사항 (Security Requirements)

| ID | 요구사항 | 근거 |
|---|---|---|
| REQ-S-001 | Tauri 2.x Capability 최소 권한 원칙 적용. 불필요한 Shell 접근 기본 차단, 외부 URL 접근 통제. | §10.1 |
| REQ-S-002 | Frontend는 파일 시스템을 직접 조작하지 않는다. 모든 경로 인자는 Backend/Core에서 정규화(`canonicalize`) 및 검증한다. | §3.4, §10.1 |
| REQ-S-003 | Path Traversal(`..`), 심볼릭 링크, Windows Junction, Volume Mount Point를 통한 Root Directory 경계 탈출을 차단한다. | §5.6, §10.1 |
| REQ-S-004 | 사용자 명시적 동의 없이 파일 메타데이터나 본문을 외부 네트워크로 전송하지 않는다. | §7.3, §20.3 |
| REQ-S-005 | 로그 및 오류 메시지에 문서 본문 전체나 불필요한 개인정보를 남기지 않는다. | §10.3 |
| REQ-S-006 | 향후 자동 업데이트 도입 시 서명 키 검증 및 배포 보안을 적용한다. | §14 |

---

## 5. UI 요구사항 및 참조 이미지(`sample.png`) 메모

- **기본 워크플로우 화면:** Dashboard(폴더 선택·요약), Analysis(분류 결과·근거·신뢰도), Preview(Before/After·이동 목록·경고), History(트랜잭션 이력·Undo/Recovery), Settings(규칙·임계값·제외 패턴·향후 AI 설정).
- **UI 상호작용 원칙:**
  - 장시간 작업의 실시간 진행률 및 취소 버튼 제공
  - 파일 이동 전 Preview 필수 노출
  - 위험·부분 실패·충돌 상황에 대한 명확한 확인 대화상자
  - 사용자 이해 가능한 오류 메시지(내부 stack trace 대신 코드+설명+권장 조치)
- **확정 UI 방향 (ADR-14, 2026-12-20):** 프로젝트 루트의 [sample.png](../sample.png)를 방향성 참조로 삼아 **다크 테마 기본 + 좌측 내비게이션 사이드바 + 우측 듀얼 패널 탐색기(원본/변경 예정 Before/After 비교 및 파일 탐색)** 레이아웃을 적용한다. 기본 언어는 **`ko-KR`**, 보조 언어는 **`en-US` (로컬 번들 i18n)** 로 제공한다. *(라이트/시스템 테마 전환 옵션은 유지)*

---

## 6. 범위 제외(Out of Scope — 초기 릴리스 v1.0)

- 클라우드 스토리지(OneDrive/Google Drive 등) API 직접 연동 및 원격 백업
- 스캔된 이미지 PDF에 대한 OCR 처리
- 레거시 바이너리 Office 형식(`.doc`, `.xls`, `.ppt`) 본문 파싱
- 외부 AI API / 로컬 LLM 통합 (Phase 10에서 선택적 확장)
- 온라인 라이선스 활성화 및 자동 업데이트 (Phase 9에서 검토)
- macOS / Linux 데스크톱 패키징 (아키텍처만 이식 가능하게 유지)

---

## 7. 문서 간 추적성

| 요구사항 영역 | 상세 설계 문서 |
|---|---|
| 모호성·모순 및 의사결정 옵션 | [ambiguities-and-contradictions.md](./ambiguities-and-contradictions.md) |
| Workspace·모듈·IPC·오류·보안 | [architecture.md](./architecture.md) |
| SQLite 스키마·캐시·영속화 | [database.md](./database.md) |
| 추출·토큰화·분류·그룹핑·명명 | [classification-algorithm.md](./classification-algorithm.md) |
| 안전 이동·Journal·Rollback·Undo | [transaction-and-recovery.md](./transaction-and-recovery.md) |
| 개발 단계·테스트·완료 조건 | [development-plan.md](./development-plan.md) |
