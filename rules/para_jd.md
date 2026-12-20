---
schema_version: "1.2"
algorithm_name: "PARA-JD-Hybrid-Adaptive"
description: "PARA(실행 가능성) + Johnny.Decimal('숫자. 폴더네임' 표준) + 확장자·규격별 하위 분류(ITCS 실사용 구조 반영) + AI 시맨틱 분류 하이브리드 알고리즘"
max_folder_depth: 4
naming_convention:
  date_format: "YYYY-MM-DD"
  separator: "_"
  johnny_decimal_format: "NN. Name" # 예: 20. Areas/21. Finance_Tax, 30. Resources/31. Study_Docs
  max_filename_length: 80
  strip_redundant_suffixes: ["최종", "진짜최종", "final", "FINAL", "v_final", "복사본", "copy"]
ai_policy:
  confidence_threshold: 0.78
  fallback_folder: "00. Inbox/00.01. Needs_Review"
  unnumbered_fallback_folder: "30. Resources/99. Etc"
  preserve_original_filename: false
safety_policy:
  never_touch_patterns:
    - ".git/**"
    - "node_modules/**"
    - "*.app/**"
    - "Windows/**"
    - "Program Files*/**"
    - "AppData/**"
    - ".organizer_quarantine/**"
  duplicate_action: "QUARANTINE" # QUARANTINE | SKIP
  conflict_resolution: "APPEND_COUNTER" # APPEND_COUNTER | SKIP
---

# PARA-JD 하이브리드 폴더 정리 마스터 알고리즘

이 문서는 PC 폴더 정리 앱(FolderPilot)이 파일 시스템을 분석하고 분류할 때 참조하는 **최상위 정책 및 실행 알고리즘 명세서**입니다.  
`v1.2`는 실제 `D:\BackUp\2.Company\ITCS` 수동 최종 정리 구조를 기준으로 확장자별 버킷(`DOCX`, `HWPX`, `MD`, `PDF`, `PPTX`, `XLS`)과 표준 규격 하위 폴더(`IEEE`, `KEPIC`, `EPRI`, `NUREG`, `KINS` 등) 및 `40. Archive/41. Completed_Projects/기기사양서` 규칙을 반영했습니다.

## 1. 핵심 설계 철학 (Why PARA-JD?)

1. **PARA (실행 가능성 우선 원칙):** 파일을 *무엇인가(형식)*가 아니라 ***어디에 쓰이는가(목적과 시급성)***에 따라 4대 영역(`10`~`40`)으로 분류합니다.
2. **Johnny.Decimal (고정 주소 및 얕은 깊이 원칙):** 최상위 폴더에 10단위 번호(`00.`, `10.`, `20.`, `30.`, `40.`, `90.`)를 부여하고, **모든 정리된 번호형 폴더는 반드시 `"숫자. 폴더네임"` 형태**를 사용합니다. `30. Resources/31. Study_Docs` 하위는 `{확장자}/{규격 또는 주제}` 구조까지 **최대 4단계**를 허용하며, Johnny.Decimal 번호가 부여되지 못한 폴더/파일은 반드시 **`30. Resources/99. Etc`**로 취합합니다.
3. **Zero-Inbox & 자동 노화(Aging):** 신규·검토 필요 파일은 `00. Inbox`를 거치며, 완료된 사양서 및 오래된 프로젝트는 `40. Archive`로 이관됩니다.

---

## 2. 마스터 디렉터리 트리 (Target Taxonomy)

모든 번호형 폴더는 **`"숫자. 폴더네임"`** 형식(예: `30. Resources/31. Study_Docs/PDF/IEEE`)을 사용합니다.

```yaml
# [MACHINE_READABLE_TAXONOMY]
taxonomy:
  00. Inbox:
    purpose: "임시 보관, 방금 다운로드한 파일, AI 신뢰도 미달 검토 대기열"
    subfolders:
      - "00.01. Needs_Review"     # AI 분류 신뢰도 < 0.78 또는 검토가 필요한 파일
      - "00.02. Installers_Temp"  # 설치 파일(.exe, .dmg, .msi), 임시 압축파일

  10. Projects:
    purpose: "명확한 마감일과 목표가 있는 현재 진행 중인 작업"
    subfolders:
      - "11. Work_Active"         # 진행 중인 업무 문서, 절차서 초안, 검토지침, V&V
      - "12. Personal_Active"     # 진행 중인 개인 프로젝트 (이사, 여행 계획, 사이드 프로젝트 등)

  20. Areas:
    purpose: "마감일은 없으나 지속적으로 관리해야 하는 삶의 책임 영역"
    subfolders:
      - "21. Finance_Tax"         # 영수증, 급여명세서, 세금, 계약서, 은행 서류
      - "22. Health_Medical"      # 건강검진, 처방전, 보험 서류
      - "23. Career_Admin"        # 이력서, 신분증 사본, 증명서, 자격증
      - "24. Media_Personal"      # 개인 사진 및 영상 (하위 연도/월 자동 생성: YYYY/MM)

  30. Resources:
    purpose: "향후 참고할 가치가 있는 관심 분야 자료, 규격 문서, 학습 데이터, 에셋"
    subfolders:
      - "31. Study_Docs"          # 논문, 규격, 기술 보고서, 매뉴얼 (하위 DOCX/HWPX/MD/PDF/PPTX/XLS)
      - "32. Design_Assets"       # 폰트, 아이콘, 템플릿, 스톡 이미지
      - "33. Dev_Tech"            # 코드 스니펫, 아키텍처 문서, 기술 자료
      - "34. Screenshots_Clips"   # 웹 스크랩, 화면 캡처
      - "99. Etc"                 # Johnny.Decimal이 없는 항목 및 미분류 자료 최종 취합

  40. Archive:
    purpose: "완료된 프로젝트, 예비/확정 기기사양서, 비활성 장기 보관 파일"
    subfolders:
      - "41. Completed_Projects"  # 완료·이관된 항목 및 기기사양서 하위 폴더
      - "42. Old_Backups"         # 구버전 백업 및 오래된 아카이브

  90. System_Quarantine:
    purpose: "중복 파일 및 삭제 예정 파일의 안전한 임시 격리소 (14일 후 비우기)"
```

### `30. Resources/31. Study_Docs` 권장 하위 구조 (ITCS 기준)

```text
30. Resources/31. Study_Docs/
├── DOCX/                         # .doc, .docx (장절 분석, 설계 반영표 등)
├── HWPX/                         # .hwpx (번역·별첨 한글 문서)
├── MD/                           # .md, .markdown
│   ├── IEEE/                     # IEEE 표준 Markdown (2개 이상)
│   ├── KEPIC/                    # KEPIC, ENB, END, ENE, EME, QAP Markdown (2개 이상)
│   └── NUREG/                    # NUREG Regulatory Guide Markdown (2개 이상)
├── PDF/                          # .pdf
│   ├── Cabinet/                  # 캐비닛 도면/사양 (*Cabinet*)
│   ├── EPRI/                     # EPRI 기술보고서 (EPRI TR-107330 등)
│   ├── IEEE/                     # IEEE 표준 PDF (603, 7-4.3.2, 323, 384 등)
│   ├── KEPIC/                    # KEPIC, EME, ENB, END, ENE PDF
│   ├── KINS/                     # KINS / 원전 안전심사·규제지침 (3.x, 7.x 등)
│   ├── 맛집/                     # 반복 접두사 주제 PDF (2개 이상)
│   └── 보호계통/                 # 보호계통 (RPS/ESFAS) PDF
├── PPTX/                         # .ppt, .pptx
└── XLS/                          # .xls, .xlsx
    ├── EPRI/                     # EPRI 매트릭스 테이블
    ├── IEEE/                     # IEEE 요구사항 분석표
    └── KEPIC/                    # KEPIC CODE study 표
```

---

## 3. 4단계 하이브리드 의사결정 알고리즘

앱은 대상 파일 $f$ 에 대해 반드시 아래의 **우선순위(Stage 1 → Stage 4)** 순서대로 평가하며, 먼저 일치하는 단계에서 라우팅을 확정(First-Match)합니다.

### Stage 1: 안전 필터링 및 중복 제거 (Pre-Filter & Dedup)
1. **보호 경로 제외:** 프론트매터의 `never_touch_patterns`에 해당하거나 시스템/숨김 속성을 가진 파일은 즉시 `SKIP`.
2. **프로젝트 단위 보호 (Atomic Folder Rule):** 폴더 내부에 `.git`, `package.json`, `Cargo.toml`, `pyproject.toml`, `.xcodeproj` 중 하나라도 존재하면 폴더 전체를 단일 단위로 취급합니다.
3. **3단계 중복 탐지:** 크기(Size) 동일 → 앞/뒤 4KB 샘플 해시 동일 → `BLAKE3` 전체 해시 동일 시 중복으로 확정하며, 사본은 `90. System_Quarantine`으로 이동합니다.

### Stage 2: 결정론적 고속 규칙 (Deterministic Fast-Path)
AI 호출 없이 메타데이터·확장자·파일명 패턴만으로 우선 분류합니다.  
`KEPIC` 시리즈는 `KEPIC` 외에도 **`ENB`, `END`, `ENE`, `EME`, `QAP`**를 포함하며, 하나의 파일명에 `KEPIC`과 `IEEE`가 동시에 있으면 **`KEPIC` 규칙을 우선**합니다.

```yaml
# [MACHINE_READABLE_RULES]
rules:
  - id: "R01_Installers"
    match:
      extensions: [".exe", ".msi", ".dmg", ".pkg", ".deb", ".AppImage"]
    action:
      target: "00. Inbox/00.02. Installers_Temp"

  - id: "R02_Personal_Photos_EXIF"
    match:
      extensions: [".jpg", ".jpeg", ".heic", ".raw", ".dng", ".mp4", ".mov"]
      has_exif_date: true
    action:
      target: "20. Areas/24. Media_Personal/{exif.year}/{exif.month}"
      rename_template: "{exif.year}-{exif.month}-{exif.day}_{exif.time}_{orig_name}"

  - id: "R03_Screenshots"
    match:
      extensions: [".png", ".jpg"]
      filename_regex: "(?i)(screenshot|스크린샷|화면\\s?캡처|capture|snip)"
    action:
      target: "30. Resources/34. Screenshots_Clips/{mtime.year}-{mtime.month}"

  - id: "R04_Finance_Keywords"
    match:
      extensions: [".pdf", ".xlsx", ".csv"]
      filename_regex: "(?i)(영수증|청구서|명세서|세금계산서|invoice|receipt|tax|statement)"
    action:
      target: "20. Areas/21. Finance_Tax/{mtime.year}"

  - id: "R05_Design_Assets"
    match:
      extensions: [".ttf", ".otf", ".woff2", ".fig", ".psd", ".ai", ".svg"]
    action:
      target: "30. Resources/32. Design_Assets"

  - id: "R06_Archive_Device_Spec"
    match:
      filename_regex: "(?i)(기기사양서)"
    action:
      target: "40. Archive/41. Completed_Projects/기기사양서"

  - id: "R07_Study_MD_KEPIC"
    match:
      extensions: [".md", ".markdown"]
      filename_regex: "(?i)(kepic|enb|end|ene|eme|qap)"
    action:
      target: "30. Resources/31. Study_Docs/MD/KEPIC"

  - id: "R08_Study_MD_IEEE"
    match:
      extensions: [".md", ".markdown"]
      filename_regex: "(?i)(ieee)"
    action:
      target: "30. Resources/31. Study_Docs/MD/IEEE"

  - id: "R09_Study_MD_NUREG"
    match:
      extensions: [".md", ".markdown"]
      filename_regex: "(?i)(nureg)"
    action:
      target: "30. Resources/31. Study_Docs/MD/NUREG"

  - id: "R10_Study_PDF_KEPIC"
    match:
      extensions: [".pdf"]
      filename_regex: "(?i)(kepic|enb|end|ene|eme|qap)"
    action:
      target: "30. Resources/31. Study_Docs/PDF/KEPIC"

  - id: "R11_Study_PDF_IEEE"
    match:
      extensions: [".pdf"]
      filename_regex: "(?i)(ieee)"
    action:
      target: "30. Resources/31. Study_Docs/PDF/IEEE"

  - id: "R12_Study_PDF_EPRI"
    match:
      extensions: [".pdf"]
      filename_regex: "(?i)(epri)"
    action:
      target: "30. Resources/31. Study_Docs/PDF/EPRI"

  - id: "R13_Study_PDF_KINS"
    match:
      extensions: [".pdf"]
      filename_regex: "(?i)(kins|내환경검증|전자기\\s?장해|접속집합체|케이블\\s?및\\s?전선이음|원자로정지계통|계측\\s?및\\s?제어)"
    action:
      target: "30. Resources/31. Study_Docs/PDF/KINS"

  - id: "R14_Study_PDF_Cabinet"
    match:
      extensions: [".pdf"]
      filename_regex: "(?i)(cabinet)"
    action:
      target: "30. Resources/31. Study_Docs/PDF/Cabinet"

  - id: "R15_Study_PDF_Protection"
    match:
      extensions: [".pdf"]
      filename_regex: "(?i)(보호계통)"
    action:
      target: "30. Resources/31. Study_Docs/PDF/보호계통"

  - id: "R16_Study_PDF_Dining"
    match:
      extensions: [".pdf"]
      filename_regex: "(?i)(맛집)"
    action:
      target: "30. Resources/31. Study_Docs/PDF/맛집"

  - id: "R17_Study_XLS_EPRI"
    match:
      extensions: [".xls", ".xlsx"]
      filename_regex: "(?i)(epri)"
    action:
      target: "30. Resources/31. Study_Docs/XLS/EPRI"

  - id: "R18_Study_XLS_IEEE"
    match:
      extensions: [".xls", ".xlsx"]
      filename_regex: "(?i)(ieee)"
    action:
      target: "30. Resources/31. Study_Docs/XLS/IEEE"

  - id: "R19_Study_XLS_KEPIC"
    match:
      extensions: [".xls", ".xlsx"]
      filename_regex: "(?i)(kepic|enb|end|ene|eme|qap)"
    action:
      target: "30. Resources/31. Study_Docs/XLS/KEPIC"

  - id: "R20_Study_DOCX"
    match:
      extensions: [".doc", ".docx"]
    action:
      target: "30. Resources/31. Study_Docs/DOCX"

  - id: "R21_Study_HWPX"
    match:
      extensions: [".hwpx"]
    action:
      target: "30. Resources/31. Study_Docs/HWPX"

  - id: "R22_Study_PPTX"
    match:
      extensions: [".ppt", ".pptx"]
    action:
      target: "30. Resources/31. Study_Docs/PPTX"
```

### Stage 3: AI 시맨틱 분류 (Semantic Fallback)
Stage 2에 매칭되지 않은 문서(`.pdf`, `.hwp`, `.md`, `.txt`, `.xlsx`) 및 일반 이미지만 AI 보조 분류로 전달합니다.

* **입력 컨텍스트:** 파일명, 확장자, 생성/수정일, 키워드/본문 요약, 그리고 본 문서의 `taxonomy` 정의.
* **AI 판단 기준 (Decision Heuristic):**
  1. 현재 진행 중인 업무/검토/시험관리 절차서·V&V 적용 문서인가? → `10. Projects/11. Work_Active`
  2. 세금·계약·건강·신분·생활 관리와 관련된 지속적 증빙인가? → `20. Areas`
  3. 참고용 규격/분석/매뉴얼/기술 문서인가? → 확장자별로 `30. Resources/31. Study_Docs/{DOCX|HWPX|MD|PDF|PPTX|XLS}` 아래 배치하며, 같은 규격(`IEEE`, `KEPIC`, `EPRI`, `NUREG`, `KINS`) 또는 반복 주제(2개 이상)가 있으면 해당 이름의 하위 폴더로 구분.
  4. 완료된 검토 결과·과거 매뉴얼·예비/확정 기기사양서인가? → `40. Archive/41. Completed_Projects` (기기사양서는 하위 `기기사양서/`).
  5. Johnny.Decimal 번호를 부여할 수 없는 항목인가? → `30. Resources/99. Etc`
* **참고 (확장자 기반 `Study_Docs` 수동 분류 기준):**
  - 원전 안전 규제/심사 지침(`3.3`, `3.6`, `3.7`, `3.9`, `3.10`, `3.11`, `7.1`, `7.2` 등 번호형 지침 PDF)은 `30. Resources/31. Study_Docs/PDF/KINS/`에 취합합니다.
  - `.hwp` 초안 절차서나 판별이 모호한 스캔/클립보드 파일은 `00. Inbox/00.01. Needs_Review`에 유지합니다.
* **안전 임계치 및 Johnny.Decimal 강제:**
  - 반환된 `confidence`가 `0.78` 미만이면 임의로 이동하지 않고 `00. Inbox/00.01. Needs_Review`로 보냅니다.
  - 최상위 대상 폴더가 Johnny.Decimal(`"숫자. 폴더네임"`) 형식에 맞지 않으면 반드시 **`30. Resources/99. Etc`**로 취합합니다.

### Stage 4: 자동 수명 주기 및 노화 정책 (Lifecycle & Aging)
정기 스케줄(예: 주 1회)로 실행되어 폴더가 다시 어지러워지는 것을 방지합니다.

1. **임시 파일 정리:** `00. Inbox/00.02. Installers_Temp` 내 생성 후 **30일 경과** 파일 → `90. System_Quarantine` 이동 제안.
2. **프로젝트 자동 아카이빙:** `10. Projects` 내 하위 폴더 전체의 최근 수정일(`mtime`)이 **90일 이상 경과** → `40. Archive/41. Completed_Projects/{year}/`로 이동 제안.
3. **격리소 비우기:** `90. System_Quarantine` 내 이동 후 **14일 경과** 파일 → 영구 삭제 승인 요청.

---

## 4. 표준 파일명 및 폴더명 정규화 규칙 (Naming Standard)

1. **Johnny.Decimal 폴더명 형식:** 모든 번호형 폴더는 반드시 **`숫자. 폴더네임`**(예: `00. Inbox`, `00.01. Needs_Review`, `20. Areas`, `21. Finance_Tax`, `30. Resources`, `31. Study_Docs`, `99. Etc`)으로 작성합니다. 기존의 `숫자_폴더네임` 형태는 자동으로 `숫자. 폴더네임`으로 정규화됩니다.
2. **미분류/무번호 폴더 취합:** Johnny.Decimal 번호가 없는 정리 대상 폴더는 모두 **`30. Resources/99. Etc`** 아래로 취합합니다.
3. **ISO 8601 날짜 접두사:** 문서·영수증·회의록·사진은 가능한 경우 `YYYY-MM-DD_`로 시작해 시간순 정렬을 돕습니다.
4. **불필요한 버전 꼬리표 정제:** `_최종`, `_진짜최종`, `_final`, ` - 복사본` 등을 제거하고, 동일 날짜/동일 제목 파일이 여러 개면 수정 시각 기준으로 `_v01`, `_v02` 순번을 부여합니다.
5. **OS 호환 문자 정제:** `\ / : * ? " < > |` 문자는 `_`로 치환하고, 연속된 공백이나 언더바(`___`)는 단일 `_`로 축소합니다.
