# FolderPilot 설계 문서 인덱스 및 검토 요청서

- **프로젝트:** FolderPilot (Tauri 2.x + Rust + React/TypeScript Windows Desktop Application)
- **근거 문서:** [Master Prompt FolderPilot.md](../Master%20Prompt%20FolderPilot.md), [prompt_요구사항분석.md](../prompt_%EC%9A%94%EA%B5%AC%EC%82%AC%ED%95%AD%EB%B6%84%EC%84%9D.md)
- **현재 단계:** 설계 확정 완료 (Phase 1 구현 착수 대기)

---

## 1. 문서 목록 및 요구사항 매핑

| `prompt_요구사항분석.md` 항목 | 설계 문서 | 주요 내용 |
|---|---|---|
| 1. 전체 요구사항 분석 | [requirements.md](./requirements.md) | 기능(REQ-F-001~020), 비기능(REQ-NF-001~011), 보안(REQ-S-001~006), 범위 제외 항목 |
| 2. 기술적 모순 및 모호한 부분 식별 | [ambiguities-and-contradictions.md](./ambiguities-and-contradictions.md) | 15건의 모순/모호성/제약(AMB-01~15) 및 ADR 권장 해결안 |
| 3. Rust 프로젝트 아키텍처 설계 | [architecture.md](./architecture.md) | Workspace 구조, Core 독립성, 의존성 후보, Type-State 승인, `FileSystem` trait, IPC 계약, 오류/로깅/보안 |
| *(보조)* 데이터베이스 설계 | [database.md](./database.md) | SQLite(`bundled`, WAL) 9개 테이블 스키마, `extraction_cache`, Journal-DB 동기화 규칙 |
| 4. 파일 분류 알고리즘 설계 | [classification-algorithm.md](./classification-algorithm.md) | 이동 단위(`SmartUnit`), 20개 확장자 추출 가드, 한/영 토크나이저, TF-IDF + Taxonomy + 클러스터링, 신뢰도, 최소 2개 규칙, 명명 |
| 5. 파일 이동 및 복구 메커니즘 설계 | [transaction-and-recovery.md](./transaction-and-recovery.md) | 상태 머신, 외부 NDJSON Journal, 동일/교차 볼륨 이동, Windows 예외, 취소, 크래시 복구 결정표, Undo/Rollback |
| 6. 개발 단계별 작업 계획<br>7. 테스트 및 완료 조건 정의 | [development-plan.md](./development-plan.md) | Phase 1~10 의존성 그래프, 작업 상세, 단위/통합/크래시/오프라인 테스트, 객관적 완료 조건(DoD) |

> 참고: `docs/user_manual.md`는 구현 완료 시점(Phase 9)에 실제 UI 기준으로 작성한다.

---

## 2. 확정 의사결정 기록 (2026-12-20)

아래 8개 항목이 확정되어 모든 설계 문서에 반영되었습니다.

| ID | 확정 내용 | 반영 문서 |
|---|---|---|
| **ADR-01** (`AMB-01`) | 논리적 스테이징 + **단일 홉(Single-Hop) 이동** + **`SmartUnit`**(프로젝트 폴더 보존, 일반 폴더 전개) 기본 적용 | `requirements.md`, `transaction-and-recovery.md`, `database.md` |
| **ADR-02** (`AMB-02`) | 재실행 시 **`Incremental`** 기본 적용 + **`00. Resources/` 내부 항목 재분류 후보 포함 기본 설정 ON 옵션 제공**(`organizer.reclassify_resources_on_rerun = true`) | `requirements.md`, `classification-algorithm.md`, `database.md` |
| **ADR-03** (`AMB-03`) | 이동 후 새로 완전히 비게 된 디렉터리를 Preview 확인 하에 깊은 순서로 삭제(기본 체크 ON, Undo 시 `CREATE_DIR` 복원, `desktop.ini`/`Thumbs.db` 잔류 시 유지) | `transaction-and-recovery.md`, `database.md` |
| **AMB-05** | 무결성 검증 기본값 **`balanced`** (동일 볼륨 rename: `size+mtime+file_id`, 교차 볼륨: 항상 전체 BLAKE3 검증) | `transaction-and-recovery.md`, `database.md` |
| **ADR-06** (`AMB-06`) | 하이브리드 로컬 분류기 + **`Medium` 신뢰도는 주제 폴더 배치 + "검토 필요" 경고 배지** + 최소 2개 규칙은 최종 그룹 기준 적용 + 오프라인 한/영 토크나이저 | `ambiguities-and-contradictions.md`, `classification-algorithm.md` |
| **AMB-08** | **WebView2 Runtime 미설치 PC**의 경우 다운로드를 위해 인터넷 연결이 필요하다는 안내 메시지 표시 추가 | `requirements.md`, `ambiguities-and-contradictions.md`, `development-plan.md` |
| **AMB-11** | 연속 트랜잭션 Undo 시 **Root별 `LIFO 강제`** 기본 적용 | `transaction-and-recovery.md`, `ambiguities-and-contradictions.md` |
| **ADR-14** (`AMB-14`) | [sample.png](../sample.png) 기반 **다크 듀얼 패널 탐색기 UI** 적용 및 **`ko-KR` 기본 + `en-US` 로컬 번들 i18n** | `requirements.md`, `architecture.md`, `development-plan.md`, `database.md` |

Phase 1 (Project Foundation) 구현을 시작하려면 승인해 주세요.
