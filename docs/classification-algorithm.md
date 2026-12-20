# FolderPilot 로컬 파일 분류 및 그룹핑 알고리즘 설계

- **문서 상태:** 확정 (사용자 결정 반영 — 2026-12-20)
- **설계 목표:** 외부 AI API 없이 완전 오프라인 환경에서 **설명 가능하고, 결정론적이며, 보수적인(불확실하면 `00. Resources`에 보존)** 한국어/영어 혼합 문서·코드 분류 엔진을 구현한다.

---

## 1. 전체 파이프라인

```text
[1] Unit Detection (이동 단위 결정: 원자적 폴더 vs 전개 파일)
         │
         ▼
[2] Content Extraction (20개 확장자, 크기/타임아웃/인코딩/ZIP bomb/catch_unwind 가드)
         │
         ▼
[3] Normalization & Tokenization (한/영 혼합, camelCase/snake_case, 불용어 제거)
         │
         ▼
[4] Feature Vector Construction (가중 필드별 TF-IDF)
         │
         ▼
[5] Hybrid Classification
    ├─ [5a] Seed Taxonomy Matching (오프라인 내장 도메인 사전 + 확장 JSON)
    └─ [5b] Unsupervised Similarity Clustering (미매칭 항목 대상 코사인 유사도)
         │
         ▼
[6] Confidence Calibration & Evidence Generation (High / Medium / Low)
         │
         ▼
[7] Topic Grouping (단일 소속, 최소 2개 규칙, Medium 정책, 사용자 오버라이드 반영)
         │
         ▼
[8] Deterministic Folder Naming (00. Resources, 01. Topic Name, Windows 금지문자 치환)
```

---

## 2. 이동 단위(Unit) 결정 규칙 (부모-자식 중복 방지)

하나의 항목은 오직 **단 하나의 이동 단위**로만 분류·계획에 진입한다.

- **`SmartUnit` (권장 기본):**
  - 스캔 단계에서 디렉터리가 다음 **프로젝트/번들 마커** 중 하나 이상을 포함하면 `ATOMIC_FOLDER`로 확정하고, **하위 모든 파일은 이동/분류 큐에서 제외**한다.
    - 마커 예시: `.git/`, `Cargo.toml`, `package.json`, `pom.xml`, `build.gradle`, `pyproject.toml`, `*.sln`, `CMakeLists.txt`, `Makefile`, `go.mod`, `.obsidian/`, `*.xcodeproj`, `*.app/`
    - 예외: Root Directory 자체에 마커가 있는 경우(예: 사용자가 프로젝트 폴더 자체를 Root로 선택한 경우)는 경고를 표시하고 정리 대상 자동 해제를 제안한다.
  - 원자 폴더의 분류 Feature는 **폴더명 + 마커 유형 + 내부 상위 20개 파일명·확장자·README 요약**을 집계해 구성한다(폴더 전체를 깊이 파싱해 느려지지 않도록 상한 제한).
  - 마커가 없는 일반 폴더(예: `Downloads/`, `문서정리/`, `새 폴더/`)는 `CONTAINER_FLATTENED`로 표시하고 내부 파일을 개별 `MOVE_TARGET`으로 전개한다.
- **`PreserveFolders`:** 최상위 디렉터리 전체를 `ATOMIC_FOLDER`로 취급.
- **`FlattenAll`:** 보호 마커 폴더만 경고하고 모든 일반 파일을 전개.

---

## 3. 콘텐츠 추출 사양 (20개 확장자)

| 카테고리 | 확장자 | 추출 전략 | 안전 가드 |
|---|---|---|---|
| PDF | `.pdf` | 텍스트 레이어 추출 (상위 50페이지) | `catch_unwind`, 50MB/5s, 텍스트 0자 → `NO_TEXT`, 암호화 → `ENCRYPTED` |
| Word | `.docx` | ZIP 내 `word/document.xml` + core props(`title`, `subject`) | XML 텍스트만 스트리밍 추출, ZIP 해제 비율/크기 상한 |
| Excel | `.xlsx` | 시트명 + `xl/sharedStrings.xml` + 상위 N셀 | 거대 수치 행 스킵, 헤더·문자열 우선 |
| PowerPoint | `.pptx` | 슬라이드별 `ppt/slides/slide*.xml` 제목/본문 텍스트 | XML 스트리밍 추출 |
| 일반 텍스트/문서 | `.txt`, `.md`, `.csv`, `.ini` | 인코딩 자동 감지 후 앞부분 200KB 추출 (`.csv`는 헤더+샘플 200행) | `encoding_rs` + `chardetng` (`UTF-8`, `UTF-16`, `CP949/EUC-KR`) |
| 마크업/설정 | `.html`, `.htm`, `.xml`, `.json`, `.yaml`, `.yml` | 태그/문법 기호 제거 후 키명·제목(`<title>`, `<h1>`)·문자열 값 추출 | 대용량 번들/미니파이 파일 상한 적용 |
| 소스 코드 | `.c`, `.h`, `.cpp`, `.hpp`, `.rs`, `.py` | 파일명·주석·import/include/use 경로·함수/구조체 식별자 우선 추출 | 상수/바이너리 배열 리터럴 제외 |
| 미지원 형식 | 그 외 (`.dat`, `.png`, `.zip`, `.bin` 등) | 본문 미추출 (`UNSUPPORTED`), 파일명·경로·확장자 메타데이터만 사용 | 최대 신뢰도 상한 `Medium` (단, 파일명/짝 파일 신호가 매우 강한 경우 정책에 따라 예외 검토) |

### 3.1 특수/오류 처리 규칙
- `size > 50MB` → `TOO_LARGE` (메타데이터 폴백)
- 파싱 시간 `> 5s` → `TIMEOUT` (메타데이터 폴백)
- 압축 해제 합계가 `min(250MB, 압축크기 × 50)` 초과 → `ERROR(ZipBombSuspected)` (건너뜀)
- 모든 파서 실패는 해당 파일의 `extraction_status`만 갱신하고 전체 파이프라인을 계속 진행한다.

---

## 4. 전처리 및 한/영 혼합 토크나이저 (오프라인)

1. **유니코드 정규화:** NFC 정규화 (`filename`·본문 모두 동일 기준으로 정규화).
2. **식별자 분리:**
   - `snake_case`, `kebab-case`, 점(`.`), 괄호, 언더스코어, 숫자 경계 분리 (`linux_driver_v2.c` → `linux`, `driver`)
   - `camelCase` / `PascalCase` 분리 (`HardwareDesignSpec` → `hardware`, `design`, `spec`)
3. **ASCII 토큰:** 소문자화, 길이 2 미만·순수 숫자(예: `01`, `2025`, `123`) 제거.
4. **한국어 토큰 (외부 형태소 분석기 없이 경량 오프라인 처리):**
   - 연속 한글 어절 추출(길이 ≥ 2).
   - 내장 조사/어미 접미사 테이블(`은/는/이/가/을/를/의/에/에서/으로/로/와/과/및/등` 등) 1회 스트리핑.
   - 어절 길이가 4 이상일 경우 **문자 2-gram** 보조 토큰을 낮은 가중치(`0.35`)로 추가해 복합명사(`임베디드리눅스` ↔ `임베디드`, `리눅스`) 매칭률을 높인다.
5. **불용어(Stopwords) 제거:**
   - 영/한 일반 불용어 + 파일명 노이즈 토큰(`final`, `backup`, `copy`, `draft`, `new`, `old`, `temp`, `최종`, `수정`, `사본`, `백업`, `복사본`, `문서`, `파일`, `v1`, `v2`, `rev`) + 프로그래밍 키워드(`int`, `void`, `return`, `pub`, `fn`, `def`, `import` 등).

---

## 5. 가중치 기반 Feature Vector & TF-IDF

각 항목 $d$의 토큰 가중치 $w(t, d)$는 출처 필드별 신뢰도 가중치를 반영한다.

| 출처 필드 | 기본 가중치 | 이유 |
|---|---|---|
| 파일명 (stem) | `3.0` | 사용자가 직접 붙인 가장 압축된 주제 표현 |
| 소스/헤더 페어 단서 (동일 stem) | `보너스` | `linux_driver.c` + `linux_driver.h` 강한 결합 |
| 직계 부모 폴더명 (일반 폴더) | `1.5` | 기존 문맥 보존(단, `Downloads`, `Desktop`, `새 폴더` 등 일반명은 `0.0`) |
| 문서 제목 / 마크다운 H1 / HTML `<title>` | `2.5` | 본문 핵심 요약 |
| 본문 키워드 (`#include`, `import`, 본문 텍스트) | `1.0` | 깊은 주제 신호 |
| 파일 확장자 그룹 신호 | `0.5` | 보조 신호(확장자만으로 분류하지 않기 위해 낮게 유지) |

- **TF:** Sublinear TF 사용: $\text{tf}(t, d) = 1 + \ln(\text{raw\_weighted\_tf}(t, d))$
- **IDF:** Smoothed IDF 사용: $\text{idf}(t) = \ln\frac{1 + N}{1 + \text{df}(t)} + 1$
- **L2 정규화:** 각 문서 벡터 $\vec{v}_d$를 단위 벡터로 정규화하여 파일 길이 편향 제거.

> **핵심 보정:** 문서 개수 $N$이 매우 작은 폴더(예: 파일 3~10개)에서는 IDF 변별력이 낮아지므로, **Seed Taxonomy 점수 비중을 높이고** 클러스터링은 공통 핵심 토큰이 2개 이상이거나 동일 stem 페어인 경우를 우선 묶는다.

---

## 6. 하이브리드 분류 알고리즘

### 6.1 Step A: Seed Taxonomy Matching (오프라인 내장 사전)

내장 JSON 사전(`taxonomy.default.json`)에 기술/업무/일반 주제를 정의한다. (사용자가 설정 화면 또는 커스텀 JSON으로 추가·수정·비활성화 가능)

예시 카테고리 구조:
```json
{
  "topic_key": "embedded_linux",
  "display_name": "Embedded Linux",
  "display_name_ko": "임베디드 리눅스",
  "keywords": [
    { "term": "linux", "weight": 1.0 },
    { "term": "kernel", "weight": 1.4 },
    { "term": "driver", "weight": 1.2 },
    { "term": "devicetree", "weight": 1.6 },
    { "term": "dts", "weight": 1.3 },
    { "term": "u-boot", "weight": 1.6 },
    { "term": "yocto", "weight": 1.6 },
    { "term": "임베디드", "weight": 1.2 },
    { "term": "리눅스", "weight": 1.2 }
  ],
  "extensions_hint": ["c", "h", "dts", "dtsi", "ko"],
  "min_distinct_matches": 2
}
```
- **단일 키워드 오분류 방지:** 가능하면 **서로 다른 키워드 2개 이상 매칭** 또는 높은 가중치의 파일명/강한 고유어 매칭(`weight ≥ 1.5`)이 있어야 `High`/`Medium` 진입 가능.
- `score(d, T) = min(1.0, matched_field_weighted_sum / norm_factor)`

### 6.2 Step B: Unsupervised Clustering (미매칭 / 저점수 항목 대상)

Taxonomy에서 `High`를 받지 못한 나머지 항목들에 대해:
1. **Same-Stem Grouping (강결합):** 동일 디렉터리에서 확장자만 다르거나(`report.pdf` + `report.docx`, `foo.c` + `foo.h`) 백업 접미사(`_backup`, `_v2`, `_최종`, `(1)`)만 다른 항목을 강한 엣지(`sim = 0.90`)로 연결.
2. **Cosine Similarity Graph:** 모든 미분류 쌍 $(i, j)$에 대해 $\text{sim}(i, j) = \vec{v}_i \cdot \vec{v}_j$ 계산.
   - **성능 가드:** 항목 수 $N > 2,000$일 때는 Inverted Index를 사용해 공통 토큰이 2개 이상인 후보 쌍만 유사도를 계산(최악 $O(N^2)$ 폭발 방지).
3. **결정론적 연결/클러스터링:**
   - Threshold(`sim ≥ 0.32`, 설정 가능) 이상인 엣지로 그래프 구성 후, **Average-Linkage** 또는 **Connected Components + Centroid 응집도 점검**을 수행해 "A~B, B~C만 닮고 A~C는 전혀 다른 거대 체인 그룹"을 방지한다.
   - 대표 클러스터명 생성: 클러스터 내부 항목들의 TF-IDF 합산 상위 1~2개 대표 토큰(한글/영문 원형 보존, Title Case)으로 폴더명을 생성한다(예: `Reports`, `Report Backup`이 아닌 공통 대표어 `Report` → `Reports`).

### 6.3 Step C: Taxonomy-Cluster 충돌 방지 (단일 소속 보장)

- 각 항목은 가장 높은 최종 점수(규칙 기반 타이브레이크: `confidence_score DESC` → `taxonomy 우선` → `topic_key ASC`)를 갖는 **단 하나의 `topic_key`** 에만 배정한다.
- 실행 환경과 무관하게 **완전히 결정론적(Deterministic)** 결과를 보장하기 위해 모든 정렬과 타이브레이크에 고유 키(`relative_path ASC`)를 마지막 기준으로 포함한다.

---

## 7. 신뢰도(Confidence) 산정 및 근거 기록

### 7.1 점수 → 등급 매핑 (설정 가능 기본값)

| 등급 | 기본 점수 범위 | 조건 | Preview 기본 동작 |
|---|---|---|---|
| `High` | `≥ 0.72` | 2개 이상 독립 신호 일치 (예: 파일명+본문, 또는 Taxonomy 2+키워드) | 해당 주제 폴더 배치 |
| `Medium` | `0.45 ~ 0.71` | 부분 일치, 미지원/추출불가 파일의 강한 파일명 일치, 클러스터 응집도 보통 | **주제 폴더 배치 + 경고 배지("검토 필요")** *(설정 시 `00. Resources` 유지로 전환 가능)* |
| `Low` | `< 0.45` | 근거 미약, 단일 약한 키워드 | `00. Resources` 유지 |
| `UNCLASSIFIED` | `0.00` | 신호 없음 / 추출 불가 + 일반 파일명 (`unknown_file.dat`) | `00. Resources` 유지 |

> **검증 원칙 (Master Prompt §7.2):** 위 임계값(`0.72`, `0.45`)은 초기 기준값이며, Phase 4에서 자체 테스트 코퍼스(Fixture Dataset) 기반의 정밀도/재현율 평가를 통해 보정한다. 검증 전 임의의 분류 정확도 수치를 보장하지 않는다.

### 7.2 설명 가능한 근거 (`evidence_json` 예시)

```json
{
  "source": "TAXONOMY",
  "matched_keywords": [
    { "term": "linux", "field": "filename", "contribution": 0.42 },
    { "term": "driver", "field": "filename", "contribution": 0.34 },
    { "term": "kernel", "field": "content", "contribution": 0.21 }
  ],
  "similar_items": ["linux_driver.h"],
  "extraction_status": "OK",
  "decision_reason": "Matched 3 distinct keywords across filename and source content"
}
```

---

## 8. 그룹핑 및 폴더 명명 규칙

### 8.1 최소 2개 항목 규칙

1. `Low` 및 `UNCLASSIFIED` 항목은 무조건 `00. Resources`로 분리한다.
2. 사용자 오버라이드(제외/재배정)를 반영한다.
3. 남은 항목을 `topic_key`별로 집계한다.
4. **그룹 크기 `< 2`인 주제 그룹은 해체**하고, 해당 항목을 `00. Resources`로 이동(강등 사유: `SINGLETON_GROUP`)한다.
5. `ATOMIC_FOLDER` 1개는 **항목 1개**로 계산한다(내부 파일 수로 중복 계산 금지).

### 8.2 폴더 명명 및 Windows 안전화 (`naming.rs`)

- 기본 잔류 폴더: `00. Resources`
- 주제 폴더 번호: `01.` ~ `99.` (주제 수 ≥ 100이면 자릿수 자동 확장 `001.`), 정렬 기준은 `topic_display_name ASC` (또는 항목 수 DESC — **결정론적** 고정)
- 재실행(`Incremental` 모드) 시 기존 `01. ...`, `02. ...` 번호는 고정하고, 새 주제는 `max_existing_num + 1`부터 부여한다. **`00. Resources/` 내부 항목은 기본 설정(`organizer.reclassify_resources_on_rerun = true`)에 따라 재분류 후보에 포함**되며 사용자가 옵션으로 제외할 수 있다. *(ADR-02 확정)*
- **Windows 금지 문자 치환:** `< > : " / \ | ? *` 및 제어 문자(`0x00..=0x1F`) → `_`
- **Trailing Dot / Space 제거:** Windows는 폴더명 끝의 `.`과 공백을 허용하지 않으므로 trim 처리.
- **예약 장치명 회피:** `CON`, `PRN`, `AUX`, `NUL`, `COM1`~`COM9`, `LPT1`~`LPT9` (대소문자 무관) → `_name` 접두 부여.
- **대소문자 비구분 충돌 방지:** Windows NTFS는 기본 case-insensitive이므로 `01. Reports` vs `01. reports`를 동일 충돌로 간주해 해소한다.
- **경로 길이 가드:** 최종 경로가 240자를 초과할 우려가 있으면 Preview에 경고를 표시한다(실행 계층은 `\\?\` 확장 경로 지원).

---

## 9. 향후 AI 확장 인터페이스 (`ai_provider.rs`, Phase 10)

```rust
// 개념적 Trait 설계 (구현 코드 아님)
pub trait AiClassifierProvider: Send + Sync {
    fn id(&self) -> &str;
    fn requires_network(&self) -> bool; // true면 사용자 명시적 동의 확인 필수
    fn classify_batch(&self, items: &[ClassificationContext]) -> Result<Vec<AiClassificationHint>, CoreError>;
    fn suggest_topic_name(&self, cluster_terms: &[String]) -> Result<String, CoreError>;
}
```
- 기본값은 `NullProvider` (비활성).
- 향후 Local LLM 또는 External API 추가 시에도 본 파이프라인의 **Grouping(최소 2개) / Naming / Preview / Approval / Transaction** 계층을 그대로 통과한다.
