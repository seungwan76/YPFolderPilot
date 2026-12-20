# FolderPilot 파일 이동, 트랜잭션 저널 및 복구 메커니즘 설계

- **문서 상태:** 확정 (사용자 결정 반영 — 2026-12-20)
- **핵심 원칙:** OS 파일 시스템에는 다중 파일 원자성이 없다. 따라서 **"모든 변경 전 의도 기록(WAL) → 안전한 이동 → 사후 검증 → 결정론적 복구"** 상태 머신으로 데이터 무결성을 보장한다.

---

## 1. 핵심 설계 결정

1. **단일 홉(Single-Hop) 실행 (ADR-01 확정):** Preview에서 확정된 계획에 따라 원본 경로에서 최종 목적지(`00. Resources/...` 또는 `01. Topic/...`)로 1회 이동한다.
2. **외부 Append-Only Transaction Journal (이중 안전망):**
   - 위치: `%LOCALAPPDATA%\FolderPilot\journals\<tx_id>.ndjson` (정리 대상 **Root Directory 외부**에 보관해 자기 이동/삭제/오염을 방지)
   - SQLite와 독립적으로 각 레코드 작성 후 `flush()` + `sync_all()` 수행.
3. **덮어쓰기 절대 금지:** 대상 경로가 이미 존재하면(대소문자 비구분 포함) 무조건 안전한 대체 이름을 생성해 이동한다.
4. **Root 경계 강제 (`RootGuard`):** 모든 원본·대상·삭제·생성 경로는 실행 직전 Canonicalize 및 Root Prefix 검증을 통과해야 한다.

---

## 2. 트랜잭션 및 항목 상태 머신

### 2.1 트랜잭션 상태 전이 (`transactions.status`)

```mermaid
stateDiagram-v2
    [*] --> PREPARING : ApprovedPlan 수신
    PREPARING --> EXECUTING : Journal 헤더/전체 계획 fsync 완료
    EXECUTING --> COMPLETED : 모든 항목 성공/스킵
    EXECUTING --> PARTIAL_FAILED : 일부 실패 (치명 오류로 중단)
    EXECUTING --> CANCELLED : 사용자 취소 (안전 지점 중단)
    EXECUTING --> NEEDS_RECOVERY : 비정상 종료(크래시/전원 차단)
    PARTIAL_FAILED --> ROLLED_BACK : Rollback 성공
    CANCELLED --> ROLLED_BACK : Rollback 성공
    NEEDS_RECOVERY --> ROLLED_BACK : 재시작 복구(Rollback)
    NEEDS_RECOVERY --> COMPLETED : 재시작 복구(Resume 완료)
    COMPLETED --> UNDONE : 사용자 Undo 완료
```

### 2.2 개별 파일 항목 상태 전이 (`transaction_items.status`)

```text
PENDING
  │  (1) Journal: INTENT_LOGGED (source, planned_target, actual_target, size, hash_before) + fsync
  ▼
INTENT_LOGGED
  │
  ├─ [동일 볼륨] atomic rename(source → actual_target)
  │     └─ (성공) Journal: MOVED + fsync
  │
  └─ [교차 볼륨]
        ├─ copy_to_temp(source → actual_target.fp_tmp_<tx>) + fsync
        │    └─ Journal: COPYING
        ├─ verify BLAKE3(source) == BLAKE3(temp)
        │    └─ 불일치 시 temp 삭제 + 즉시 중단(FAILED)
        ├─ rename(temp → actual_target) + fsync
        │    └─ Journal: COPIED_VERIFIED (이 시점에서 원본 삭제 전 크래시 시 복구 가능!)
        └─ remove_file(source) + fsync
             └─ Journal: MOVED
```

---

## 3. Journal 파일 형식 (NDJSON)

한 줄에 하나의 JSON 레코드를 기록해 부분 쓰기(torn write)가 발생하더라도 마지막 불완전 행만 안전하게 절단·감지하고 이전 기록을 모두 보존한다.

```json
{"v":1,"type":"TX_HEADER","tx_id":"tx_019...","plan_id":"pl_019...","plan_hash":"...","root_path":"\\\\?\\C:\\Users\\...","tx_type":"ORGANIZE","integrity_mode":"balanced","total_items":42,"ts":"2026-12-20T01:00:00Z"}
{"v":1,"type":"PLAN_ITEM","seq":1,"item_id":"it_1","op":"CREATE_DIR","target":"\\\\?\\C:\\Users\\...\\01. Embedded Linux","ts":"..."}
{"v":1,"type":"PLAN_ITEM","seq":2,"item_id":"it_2","op":"MOVE_FILE","src":"...\\linux_driver.c","planned_target":"...\\01. Embedded Linux\\linux_driver.c","size":4096,"ts":"..."}
{"v":1,"type":"ITEM_INTENT","seq":2,"item_id":"it_2","actual_target":"...\\01. Embedded Linux\\linux_driver.c","method":"RENAME_ATOMIC","file_id":"...","hash_before":"...","ts":"..."}
{"v":1,"type":"ITEM_DONE","seq":2,"item_id":"it_2","actual_target":"...\\01. Embedded Linux\\linux_driver.c","hash_after":"...","ts":"..."}
{"v":1,"type":"TX_COMMITTED","tx_id":"tx_019...","succeeded":42,"failed":0,"skipped":0,"ts":"..."}
```

- **무결성 체크:** 마지막 줄이 JSON 파싱에 실패하면 비정상 종료 중 torn write로 간주하고 직전 유효 레코드까지 복원 근거로 사용한다(파싱 오류를 로그에 남기되 앞선 기록을 버리지 않음).

---

## 4. 안전한 실행 알고리즘 (`executor.rs`)

### 4.1 실행 전 Pre-flight 검증
1. `ApprovedPlan`의 `plan_hash`가 DB 원본 계획과 일치하는지 확인.
2. 모든 이동 대상의 원본 존재 여부·크기·`modified_at`을 재확인 → Preview 이후 파일이 변경되었으면 `PlanStale` 오류로 차단하고 재분석을 안내.
3. **디스크 여유 공간 확인:**
   - 동일 볼륨: 최소 메타데이터/저널 버퍼 여유(예: 16MB) 확인.
   - 교차 볼륨(임시/대상 볼륨이 다른 경우): 이동 총 바이트 × `1.05` + 64MB 이상 여유 공간 확인. 부족하면 실행 전 `DiskFull` 중단.
4. **Root Lock 획득:** 동일 Root에 중복 실행 방지.
5. **Journal 헤더 및 전체 계획 기록 + `fsync`**.

### 4.2 실행 순서
1. `CREATE_DIR` (얕은 경로 → 깊은 경로, 부모부터 생성)
2. `MOVE_FILE` / `MOVE_DIR` (부모 폴더와 자식 파일 중복 없음 보장)
3. `REMOVE_EMPTY_DIR` (ADR-03 확정: 깊은 경로 → 얕은 경로, **실제로 완전히 비어 있을 때만** 삭제 — `desktop.ini`, `Thumbs.db` 등 숨김 파일 잔류 시 건너뜀, Undo 시 `CREATE_DIR` 복원)

### 4.3 파일명 충돌 해소 규칙 (`AUTO_RENAME`)
- 확인 시 **Windows 대소문자 비구분** 규칙으로 충돌 검사(`lowercase` 비교).
- 대체 이름 생성: `stem (1).ext`, `stem (2).ext`, ... (확장자 없는 파일/폴더는 `name (1)`).
- 예약어/금지 문자/경로 길이 가드를 대체 이름 생성 후에도 재적용.
- **경쟁 상태(TOCTOU) 방지:** 동일 볼륨 이동 시 `rename` 직전 존재 여부를 다시 확인하고, OS가 `AlreadyExists`를 반환하면 번호를 올려 재시도(최대 1,000회). *(참고: Windows `MoveFileExW`는 `MOVEFILE_REPLACE_EXISTING` 플래그를 **절대 사용하지 않는다**.)*

### 4.4 무결성 검증 정책 (`IntegrityMode`)
| 이동 방식 | `balanced` (기본 권장) | `paranoid` |
|---|---|---|
| 동일 볼륨 `RENAME_ATOMIC` | 이동 전 `size + mtime + file_id` 기록 및 이동 후 존재/`size`/`file_id` 검증 (100MB 미만은 BLAKE3 선택 캐시) | 이동 전후 전체 BLAKE3 해시 필수 비교 |
| 교차 볼륨 `COPY_VERIFY_DELETE` | **항상** 복사본 전체 BLAKE3 == 원본 BLAKE3 검증 후 원본 삭제 | 동일 (항상 전체 BLAKE3 검증) |

---

## 5. Windows 특수 상황 처리 규칙 (`platform/windows.rs`)

| 상황 | 처리 정책 |
|---|---|
| **심볼릭 링크 / Windows Junction / Mount Point** | `FILE_ATTRIBUTE_REPARSE_POINT` 감지 시 기본으로 **내부 추적 금지(`follow_links(false)`)** 및 자동 이동에서 제외(`SKIPPED_LINK`). Root 경계 탈출 원천 차단. |
| **순환 디렉터리 구조** | Reparse Point 미추적 + 방문한 `(volume_id, file_id)` 집합으로 이중 방지. |
| **읽기 전용 파일 (`ReadOnly`)** | 동일 볼륨 rename은 대부분 허용되나, 교차 볼륨 원본 삭제 또는 일부 연산 실패 시: 원본 속성 기록 → 임시 해제 → 작업 완료 → **원래 읽기 전용 속성 복원**. |
| **파일 잠금 (AV/인덱서/타 앱)** | `ERROR_SHARING_VIOLATION` / `ERROR_LOCK_VIOLATION` 시 지수 백오프(100ms, 300ms, 800ms) 최대 3회 재시도 후 `FileLocked`로 실패 기록(원본 무손실). |
| **권한 부족 (`ACCESS_DENIED`)** | 관리자 권한 강제 상승 금지. 해당 항목을 `SKIPPED`/`FAILED`로 기록하고 원본 보존. |
| **긴 경로 (`MAX_PATH > 260`)** | Canonicalized 경로에 `\\?\` (또는 UNC `\\?\UNC\`) 확장 접두사를 일관 적용. |
| **숨김 / 시스템 파일** | 기본 스캔 제외(`include_hidden = false`). 포함 옵션 활성 시에도 시스템 보호 파일(`desktop.ini`, `Thumbs.db`, `ntuser.dat`, `$RECYCLE.BIN`, `System Volume Information`)은 항상 보호 목록으로 이동 금지. |
| **Alternate Data Streams (ADS)** | NTFS 동일 볼륨 `rename` 시 자동 보존. 교차 볼륨 복사 시 경고 표시. |
| **대소문자만 다른 Rename** | 예: `foo.txt` → `FOO.txt` 충돌이 필요할 경우 임시 중간 이름 경유(단,FolderPilot은 원칙적으로 원본 파일명을 변경하지 않음). |

---

## 6. 취소(Cancellation) 처리

1. 사용자가 취소 버튼 클릭 → `CancelToken.cancel()`.
2. 실행 루프는 **현재 수행 중인 단일 파일 이동이 완료된 안전한 지점**에서만 중단한다(복사 중이면 임시 파일 `.fp_tmp_<tx>`를 삭제하고 원본 보존).
3. Journal에 `TX_CANCELLED` 기록 후 SQLite 상태를 `CANCELLED`로 갱신한다.
4. UI는 "완료 N건 / 미수행 M건"을 명확히 보여주고 **[완료된 작업 즉시 Rollback]** 또는 **[현재 상태 유지]** 선택지를 제공한다.

---

## 7. 크래시 복구 (Crash Recovery) 결정표

앱 시작 시 `check_pending_recovery()`가 미종료 Journal을 스캔하여 아래 표에 따라 상태를 판정하고 사용자에게 복구 옵션을 제시한다.

| Journal 마지막 상태 | 원본(`src`) 존재 | 대상(`dst`) 존재 | 임시(`.fp_tmp`) 존재 | 실제 상태 해석 및 자동/제안 조치 |
|---|---|---|---|---|
| `INTENT_LOGGED` | 예 | 아니오 | 아니오 | 이동 시작 전 종료 → **미이동** (무해, Rollback 불필요) |
| `INTENT_LOGGED` | 아니오 | 예 | 아니오 | `rename` 성공 직후 기록 전 종료 → **이동 완료로 간주** (Rollback 시 `dst → src` 복원) |
| `INTENT_LOGGED` / `COPYING` | 예 | 아니오 | 예 | 교차 볼륨 복사 중 종료 → **임시 파일 정리 후 원본 유지** |
| `COPYING` / `COPIED_VERIFIED` | 예 | 예 | 아니오 | 복사·검증 완료 후 원본 삭제 전 종료 → **해시 대조**: `src == dst`면 안전(Resume 시 `src` 삭제, Rollback 시 `dst` 삭제). 불일치 시 **수동 확인 필요(`CONFLICT`)** |
| `INTENT_LOGGED` | 아니오 | 아니오 | 아니오 | 외부 개입/심각 오류 → **즉시 경고(`DATA_MISSING`), 자동 처리 금지** |
| `ITEM_DONE` | - | 예 | - | 정상 이동 완료 (Rollback/Undo 시 `dst → src` 역순 수행) |

> **안전 원칙:** 원본과 대상의 해시가 다르거나 둘 다 없는 등 불확실한 상태에서는 절대 자동으로 파일을 삭제하거나 덮어쓰지 않고 사용자에게 수동 검토를 요청한다.

---

## 8. Rollback 및 Undo 설계 (`rollback.rs`, `undo.rs`)

### 8.1 Rollback vs Undo 차이
- **Rollback:** 미완료·취소·부분 실패 트랜잭션의 기수행 항목만 **역순(`seq DESC`)** 으로 원복.
- **Undo:** 완료(`COMPLETED`)된 트랜잭션을 사용자의 명시적 요청으로 **역순(`seq DESC`)** 원복. Undo 자체도 새로운 `tx_type = 'UNDO'` 트랜잭션과 Journal로 기록한다(따라서 복구 과정이 중단되어도 재복구 가능!).

### 8.2 Undo 사전 점검 (`check_undo_eligibility`)
1. **LIFO 검사 (AMB-11 확정 — 기본 강제):** 동일 Root에 해당 트랜잭션보다 나중에 완료된 미취소 트랜잭션이 존재하면 기본 차단(경고 표시).
2. **항목별 검증:**
   - `actual_target_path` 존재 여부 → 없으면 `MISSING_TARGET`
   - `source_path` 충돌 여부 → 이미 새 파일이 있으면 `SOURCE_OCCUPIED` (덮어쓰기 절대 금지)
   - 파일 내용 변경 여부 → `hash_after` (또는 `size + mtime`) 비교 → 다르면 `MODIFIED_AFTER_MOVE`
   - 파일 잠금/권한 → 이동 가능 여부 확인
3. **실행 정책:**
   - 충돌 0건 → 원클릭 Undo 실행
   - 충돌 발생 → **차단하고 충돌 목록을 표시**. 사용자가 선택 가능:
     - `취소 (아무것도 변경하지 않음)` (기본)
     - `충돌 항목만 건너뛰고 가능한 항목 복원` (`SkipConflicts`)
     - `원본 경로 충돌 시 대체 이름(restored)으로 복원` (`RenameOnConflict`)
4. **빈 디렉터리 정리:**
   - `REMOVE_EMPTY_DIR`였던 항목은 `CREATE_DIR`로 먼저 복원한 뒤 파일을 되돌린다.
   - `CREATE_DIR`로 FolderPilot이 새로 만든 `01. Topic/`, `00. Resources/` 폴더는 Undo 완료 후 **완전히 비어 있을 때만** 제거한다(사용자가 나중에 새 파일을 넣은 경우 유지).
