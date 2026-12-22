# FolderPilot

> **로컬 오프라인 우선(Offline-First) Windows 스마트 폴더 정리 데스크톱 앱**  
> Tauri 2.x · Rust (`folderpilot-core` 독립 엔진) · React 19 · TypeScript · Tailwind CSS v4

FolderPilot은 사용자가 지정한 폴더 내부의 파일과 하위 폴더를 **분석(스캔 · 콘텐츠 추출 · EXIF 촬영일 추출 · 주제/규격 분류)**한 뒤, 원본 파일을 전혀 건드리지 않는 **읽기 전용 미리보기(Preview)**에서 결과를 검토·수정하고 **명시적 승인 후 안전하게 정리**하는 Windows 10/11 (64-bit) 데스크톱 애플리케이션입니다.

![FolderPilot UI Preview](sample.png)

---

## ✨ 핵심 특징

- **오프라인 우선 동작:** 모든 핵심 기능(스캔, 추출, 분류, 미리보기, 이동, 이력, Undo/복구)이 인터넷 연결 없이 로컬에서 실행됩니다.
- **원본 보호 & 명시적 승인:** 사용자가 미리보기에서 계획을 승인(`plan_hash` 검증)하기 전까지 파일 시스템은 절대 변경되지 않습니다. 기존 파일은 어떤 경우에도 덮어쓰지 않습니다.
- **안전한 트랜잭션 & LIFO Undo:** 외부 NDJSON Transaction Journal에 의도를 먼저 기록(fsync)하고 단일 홉으로 이동합니다. 동일 볼륨 메타/`file_id` 검증, 교차 볼륨 전체 BLAKE3 검증, 중단 작업 복구, 루트별 **LIFO 강제 Undo**를 지원합니다.
- **주제별 → 서브 주제별 → 연도별 3단계 정리 (기본 모드):**
  - 예: `00. Resources/`, `01. 기술 및 규격/KEPIC/2025/`, `01. 기술 및 규격/IEEE/2026/`, `02. 이력서 및 경력/포트폴리오/2025/`, `02. 이력서 및 경력/일반/2026/`
  - 파일 포맷(`PDF`, `Markdown` 등) 대신 **주제 → 서브 주제 → 연도(파일 수정일)** 기준으로 정리하며, 상위 주제별 **최소 2개 이상** 규칙을 적용해 단독·미분류 파일은 `00. Resources/`로 이동합니다.
  - 사용자 `.md` 규칙 파일에 `group_by_format: true`를 명시하면 기존 형식별(`01. PDF/<주제>/`) 모드도 계속 사용할 수 있습니다.
  - **최상위 분류 주제 수 제한(`max_top_level_topics`):** 설정 화면 또는 `.md` 규칙 파일(`max_top_level_topics` / `max_topics` / `최대주제수`)에서 개수를 제한하면 파일 수가 많은 상위 주제만 유지하고 나머지는 폴백 폴더(`00. Resources/` 등)로 이동합니다.
- **표준 규격 접두사 & 한글/영문 하이브리드 분류:**
  - 기술 규격 접두사와 반복되는 대문자 코드 접두사 자동 통합
  - 23개 목적 기반 Seed Taxonomy + 한글 복합명사 부분 매칭 + 영문 단·복수 정규화 + **코퍼스 파일명 핵심 키워드 통합(Stage 0.5, 예: `업무리스트`)** + TF-IDF 코사인 유사도 클러스터링 + **순수 Rust 내장 LDA + NTM 앙상블 토픽 모델링**(기본 활성화, 오프라인 결정론적 동작)
  - 프로젝트 마커(`.git`, `Cargo.toml`, `package.json` 등) 및 기존 유사 구조(**Option C**: `<주제>/<서브주제>/<연도>` 원자 보존 + 연도 없는 정리 폴더 상위 주제·서브 주제 상속) 보존
  - **빈 번호 순차 채우기(Gap-fill):** 기존 높은 번호 폴더(예: `98. ...`)가 있어도 사용 중인 번호만 건너뛰고 `01.`, `02.`, ... (2자리)부터 부여하며 `.png` 등 확장자 키워드는 서브 주제에서 제외
- **사용자 정의 정리 규칙 Markdown (`.md`) 지원:**
  - 설정 화면 또는 대시보드 배지에서 원하는 `.md` 규칙 파일을 선택해 취향대로 정리 방식을 바꿀 수 있습니다.
  - 간편 규칙 포맷과 **[rules/para_jd.md](rules/para_jd.md)**(`PARA-JD-Hybrid-Adaptive`, Johnny.Decimal **`"숫자. 폴더네임"`** 표준, 무번호 항목 `00. Resources/99. Etc` 취합)를 모두 지원합니다.
- **순수 Rust EXIF·미디어 촬영일 추출기:**
  - JPEG, TIFF/DNG/RAW, HEIC/HEIF, MP4/MOV(`moov/mvhd`)의 촬영일/생성 시각을 외부 크레이트 없이 추출해 `R02_Personal_Photos_EXIF` 같은 규칙으로 연/월 분류 및 파일명 템플릿을 제안합니다.
- **미리보기(Preview) 수동 편집 및 파일명 검색:**
  - 예정 주제 폴더 **이름 변경**, **수동 폴더 추가/삭제**, 작업별 **이동 대상 폴더 드롭다운 변경**을 지원하며 변경 즉시 `plan_hash`가 재계산됩니다.
  - 우측 작업 목록의 **파일명/패턴 검색창**(부분 문자열 및 `*`/`?` 와일드카드 지원)으로 특정 파일의 **기존 위치 → 이동 예정 위치**를 즉시 조회할 수 있습니다.
- **선택적 외부 AI 보조 분류 (Google Gemini):**
  - `.env`에 유효한 `GEMINI_API_KEY`가 있으면 자동 활성화되며, 명시적 동의 후 불확실 항목의 **파일명과 상위 키워드(최대 10개, 본문 원문 제외)**만 전송합니다.
  - API 호출 실패 시 경고 후 자동으로 비활성화되고 오프라인 로컬 결과로 폴백합니다.
- **다크 듀얼 패널 UI & 다국어:** `ko-KR`(기본) / `en-US` 로컬 번들 i18n.

---

## 🔄 동작 흐름

```mermaid
flowchart LR
    A["폴더 선택"] --> B["스캔 (Read-Only)"]
    B --> C["콘텐츠 · EXIF 추출"]
    C --> D["로컬 분류 (+ 선택적 Gemini AI)"]
    D --> E["미리보기 (이름 변경 · 폴더 추가 · 이동 수정)"]
    E -->|명시적 승인 + plan_hash| F["Transaction Journal 기록 & 단일 홉 이동"]
    F --> G["작업 이력 · LIFO Undo · 중단 복구"]
```

---

## 🧠 최종 분류 알고리즘 파이프라인

기본 내장 모드(`topic_subtopic_year_mode`)와 사용자 `.md` 규칙 모드(`direct_taxonomy_mode`)는 모두 아래의 결정론적 오프라인 우선 파이프라인을 거칩니다.

1. **기존 구조 판별 (`SmartUnit` · Option C):**
   - 프로젝트 마커 폴더 및 이미 `<주제>/<YYYY>` / `<주제>/<서브주제>/<YYYY>` 구조를 갖춘 폴더는 `AtomicFolder`로 그대로 보존합니다.
   - 범용 덤프 폴더(`Downloads`, `새 폴더`, `00. Resources` 등)가 아닌 `<상위주제>/<서브주제>/파일` 구조의 파일은 상위 주제·서브 주제를 공통 상속하고 연도(`YYYY`)만 정렬합니다.
2. **사용자 `.md` 고속 규칙 (선택 시 최우선):**
   - `[MACHINE_READABLE_RULES]`의 확장자·정규식·EXIF 촬영일 규칙을 위에서 아래로 검사해 첫 일치 항목을 즉시 라우팅하며, `{mtime.year}`/`{exif.year}`/`{exif.month}` 템플릿을 치환합니다.
3. **Stage 0 — 표준 규격 / 코드 접두사 통합:**
   - `IEEE`, `KEPIC`(`ENB`/`END`/`ENE`/`EME`/`QAP`), `IEC`, `ISO` 등 표준 규격 및 반복되는 대문자 코드 접두사를 `기술 및 규격/<규격명>/<연도>` 또는 `문서 코드/<접두사>/<연도>`로 묶습니다.
4. **Stage 0.5 — 코퍼스 파일명 핵심 키워드 통합 (기본 내장 모드):**
   - 전체 파일명에서 반복되는 의미 있는 키워드(`DF >= 2`, 한글 3자 이상 / 영문 4자 이상, 불용어·확장자·숫자·버전 제외)와 복합명사 부분 문자열 일치(예: `주간업무리스트` → `업무리스트`)를 탐지합니다.
   - 특이도 가중치 점수(`DF * min(len, 8) * hangul_boost`)가 가장 높은 대표 키워드로 최상위 주제를 단일화하고, 나머지 최우선 보조 키워드를 Level 2 서브 폴더로 내려줍니다.
5. **Stage 1 — Seed / 사용자 Taxonomy 매칭:**
   - 23개 내장 주제(또는 `.md` 규칙의 `[MACHINE_READABLE_TAXONOMY]`)를 파일명(3.0)·제목(2.5)·상위 폴더(1.5)·본문(1.0) 가중치로 매칭하며, `연도별`/`{year}`/`{YYYY}` 하위 폴더를 `{mtime.year}`로 자동 치환합니다.
6. **Stage 2a — TF-IDF 코사인 유사도 & Same-Stem 클러스터링:**
   - 미분류 항목 중 동일 파일명 줄기(same-stem) 및 코사인 유사도가 높은 문서들을 먼저 묶습니다.
7. **Stage 2b — 순수 Rust 내장 LDA + NTM 앙상블 토픽 모델링 (기본 ON):**
   - 남은 미분류 문서에 대해 **LDA(Collapsed Gibbs Sampling)**와 **NTM(ProdLDA 스타일 softmax 오토인코더)**을 실행하고, 코사인 정렬 후 `0.5 * theta_lda + 0.5 * theta_ntm`으로 융합해 사후 확률 `>= 0.45`, 문서 `>= 2`개인 잠재 주제를 생성합니다.
   - `direct_taxonomy_mode`에서는 발견된 토픽 키워드를 선언된 decimal 폴더에 정렬하며, 매칭되지 않으면 규칙의 `unnumbered_fallback_folder`로 보냅니다.
8. **최종 폴더 배치 & 안전 가드 (`grouping.rs`):**
   - 기본 3단계 계층: **`<NN>. <주제>/<서브 주제>/<YYYY>/`** (확장자 형태 서브 주제 제외, `min_group_size` 상위 주제 단위 판정).
   - 번호 부여: 사용 중인 번호만 건너뛰고 `01.`, `02.`, ... 빈 번호부터 순차 부여(2자리 유지).
   - 제한 적용: `max_top_level_topics` 설정 시 파일 수가 많은 상위 `N`개 주제만 유지하고 초과 항목은 `TOPIC_LIMIT_EXCEEDED` 경고와 함께 폴백 폴더(`00. Resources/` 또는 규칙 `fallback_folder`)로 이동.
   - *(선택적)* `.env`에 유효한 `GEMINI_API_KEY`가 있고 사용자가 명시적으로 동의한 경우에만 불확실 항목의 파일명과 상위 키워드(최대 10개)로 보조 분류를 수행합니다.

---

## 🏗 아키텍처 & 폴더 구조

```text
FolderPilot/
├── crates/
│   └── folderpilot-core/        # Tauri/네트워크 의존성이 없는 독립 Rust 코어 엔진
│       ├── src/
│       │   ├── classifier/      # 토크나이저, 23개 Taxonomy, TF-IDF, LDA+NTM 토픽 모델, 접두사, rules_md 파서
│       │   ├── extractor/       # 20개 확장자 콘텐츠 추출기 + 순수 Rust EXIF 추출기
│       │   ├── organizer/       # Johnny.Decimal 명명, 그룹핑, Read-Only 플래너
│       │   ├── platform/        # RootGuard 경로 보안, Windows 파일/해시 추상화
│       │   ├── scanner/         # SmartUnit 스캐너 (Junction/Symlink 스킵, 사이클 가드)
│       │   ├── storage/         # SQLite(WAL) 저장소 및 마이그레이션
│       │   └── transaction/     # NDJSON 저널, 실행기, Undo, 롤백, 크래시 복구
│       └── tests/               # 골든 분류, 추출기, 플래닝 불변식, 트랜잭션, Undo 테스트
├── src-tauri/                   # Tauri 2.x 얇은 데스크톱 셸 (IPC · Gemini AI 어댑터 · NSIS)
│   ├── src/ai/gemini.rs         # 선택적 Gemini Interactions API 클라이언트
│   ├── src/commands/            # IPC 커맨드 (scan, analysis, execute, history, ai, system)
│   └── nsis/webview2-notice.nsh # WebView2 미설치 안내 훅 (한/영)
├── src/                         # React 19 + TypeScript + Tailwind CSS v4 UI
│   ├── pages/                   # Dashboard, AnalysisPage, PreviewPage, HistoryPage, SettingsPage
│   ├── components/              # 공통 UI 및 듀얼 패널 파일 목록
│   ├── services/tauriClient.ts  # 타입 안전 Tauri IPC 래퍼
│   └── i18n/                    # ko-KR / en-US 로컬 번역 번들
├── rules/
│   └── para_jd.md               # PARA-JD 하이브리드 규칙 예시 
├── docs/                        # 요구사항, ADR, 아키텍처, DB, 알고리즘, 사용자 매뉴얼
├── .env.example                 # 선택적 Gemini AI 환경 변수 샘플
└── Master Prompt FolderPilot.md # 마스터 개발 프롬프트 및 변경 이력
```

---

## 🛠 기술 스택

| 영역 | 기술 |
|---|---|
| Desktop Framework | Tauri 2.x |
| Core Engine | Rust (workspace, `unwrap_used = "deny"`, `unsafe_code = "warn"`) |
| Frontend | React 19, TypeScript 5.9, Vite 7, Tailwind CSS v4 |
| Storage | SQLite (`rusqlite` bundled, WAL) |
| Integrity / Parallel | BLAKE3, Rayon, Tokio |
| Extractors | `lopdf`, `zip`, `quick-xml`, `encoding_rs`, `chardetng`, 순수 Rust EXIF 파서 |
| Optional AI | Google Gemini Interactions API (`v1beta/interactions`, `reqwest` + `rustls`) |
| Installer | Windows NSIS (`FolderPilot_0.1.0_x64-setup.exe`) |

---

## 🚀 개발 및 빌드 방법

### 사전 요구 사항

- Windows 10 / 11 (64-bit)
- Rust (Edition 2024 지원 툴체인) + Visual Studio Build Tools 2022 (C++ Desktop workload)
- Node.js & `pnpm`

### 설치 및 실행

```powershell
# 프론트엔드 의존성 설치
pnpm install

# 개발 모드 실행 (Tauri 데스크톱 창)
pnpm tauri dev
```

### 검증 및 테스트

```powershell
# 프론트엔드 린트 · 타입 체크 · 프로덕션 빌드
pnpm lint
pnpm typecheck
pnpm build

# Rust 포맷 · Clippy · 전체 단위/통합 테스트
cargo fmt --all
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
```

### Windows NSIS 설치 프로그램 빌드

```powershell
# 권장: os error 32 잠금 대기·재시도가 포함된 안전 빌드 스크립트
pnpm build:win

# 또는 직접 실행
pnpm tauri build --bundles nsis
```

빌드 산출물:
- 실행 파일: `target/release/YPFolderPilot.exe`
- 설치 프로그램: `target/release/bundle/nsis/FolderPilot_0.1.0_x64-setup.exe`

> **WebView2 안내:** 대상 PC에 Microsoft Edge WebView2 Runtime이 없는 경우 NSIS 설치기가 인터넷 연결 후 다운로드하도록 한/영 안내 메시지를 표시합니다.

---

## 📝 사용자 정리 규칙 (`.md`) 사용법

앱의 **설정 → 사용자 정리 규칙 파일 (.md)** 또는 **대시보드 상단 규칙 배지**에서 원하는 `.md` 파일을 선택할 수 있습니다. (규칙을 선택하지 않으면 기본 형식별·주제별 모드로 동작합니다.)

### 1. 간편 규칙 형식

```markdown
## 기본 정책
- group_by_format: true
- min_group_size: 2

## 형식명 접두사
- IEEE -> IEEE

## 주제 키워드
- 보안점검: 취약점, 펜테스트, pentest

## 확장자 형식 폴더
- CAD: dwg, dxf
```

### 2. PARA-JD 하이브리드 형식 ([rules/para_jd.md](rules/para_jd.md))

- YAML Frontmatter(`algorithm_name`, `max_folder_depth`, `ai_policy`, `safety_policy.never_touch_patterns`)
- `# [MACHINE_READABLE_TAXONOMY]` 고정 디렉터리 트리 및 `#` 주석 키워드 (하위 폴더의 `연도별`, `{연도}`, `{year}`, `{YYYY}`, `YYYY`는 `{mtime.year}`로 자동 정규화되어 내용 기반 분류 결과에도 파일 수정일/EXIF 연도가 자동 결합됨)
- `# [MACHINE_READABLE_RULES]` Stage 2 고속 규칙 (`extensions`, `filename_regex`, `has_exif_date`, `rename_template`)
- 모든 번호형 폴더는 **`"숫자. 폴더네임"`** 형식(예: `20. Areas/21. Finance_Tax`)을 사용하며, Johnny.Decimal 번호가 없는 항목은 **`00. Resources/99. Etc`**로 취합됩니다.

---

## 🤖 선택적 외부 AI 연동 (`.env`)

외부 AI 없이도 FolderPilot은 100% 로컬로 동작합니다. 선택적으로 Google Gemini 보조 분류를 사용하려면 [.env.example](.env.example)을 참고해 프로젝트 루트(또는 `YPFolderPilot.exe` 옆)에 `.env` 파일을 생성하세요.

```env
GEMINI_API_KEY="YOUR_ACTUAL_GEMINI_API_KEY"
GEMINI_MODEL="gemini-3.8-flash"
```

- 빠른 응답(약 2~3초)이 필요하면 `GEMINI_MODEL="gemini-3.5-flash-lite"`를 권장합니다.
- `.env`는 `.gitignore`에 등록되어 있어 Git 저장소에 커밋되지 않습니다. API 키는 프론트엔드나 로그에 노출되지 않습니다.
- API 연동이 실패하면 경고 다이얼로그 표시 후 자동으로 비활성화되며 오프라인 로컬 분류로 폴백합니다.

---

## 🔒 보안 및 안전 원칙

- `RootGuard`가 선택한 루트 외부로의 경로 탈출(`..`, Symlink, Windows Junction)을 차단합니다.
- 문서 추출 시 안전 상한(50 MB 크기 / 200 KB 텍스트 / 5초 타임아웃 / PDF 50페이지 / CSV 200행 / ZIP 250 MB·50배 zip-bomb 가드)을 적용합니다.
- EXIF 추출기는 파일 선두 2 MiB만 읽고 모든 오프셋을 경계 검사합니다.
- 기존 파일 덮어쓰기를 금지하며, 이름 충돌 시 안전한 번호 접미사(`(1)`, `(2)`)로 처리합니다.
- `folderpilot-core`는 Tauri·HTTP·TLS·`dotenvy` 의존성 없이 완전 독립 크레이트로 유지됩니다.

---

## 📚 관련 문서

- [docs/README.md](docs/README.md) — 설계 문서 인덱스
- [docs/user_manual.md](docs/user_manual.md) — 사용자 매뉴얼
- [rules/para_jd.md](rules/para_jd.md) — PARA-JD 하이브리드 규칙 예시
- [Master Prompt FolderPilot.md](Master%20Prompt%20FolderPilot.md) — 마스터 요구사항 및 구현 이력

---

## 📄 라이선스

`MIT OR Apache-2.0`
