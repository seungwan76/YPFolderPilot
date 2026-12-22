---
schema_version: "1.3"
algorithm_name: "PARA-JD-Hybrid-Adaptive-Core"
description: "PARA(실행 가능성) + Johnny.Decimal('NN. Name' 표준) + 본문/메타데이터 고속 규칙 + AI 시맨틱 분류 + 후순위 확장자 폴백을 결합한 범용 폴더 정리 코어 알고리즘"
max_folder_depth: 4
profile_imports:
  - "./profiles/profile_itcs.yaml" # 필요 시 도메인 규칙 팩을 플러그인 형태로 로드
naming_convention:
  date_format: "YYYY-MM-DD"
  separator: "_"
  johnny_decimal_format: "NN. Name"
  max_filename_length: 80
  preserve_original_filename: true # 기본값: 원본 파일명 보존 (규칙에 rename_template이 명시된 경우만 변경)
  opt_in_strip_suffixes: ["최종", "진짜최종", "final", "FINAL", "v_final", "복사본", "copy"]
ai_policy:
  confidence_threshold: 0.78
  fallback_folder: "00. Inbox/00.01. Needs_Review"
  unnumbered_fallback_folder: "30. Resources/99. Etc"
  max_content_chars: 2500
safety_policy:
  never_touch_patterns:
    - ".git/**"
    - "node_modules/**"
    - "*.app/**"
    - "Windows/**"
    - "Program Files*/**"
    - "AppData/**"
    - ".organizer_quarantine/**"
  atomic_folder_markers:
    - ".git"
    - "package.json"
    - "Cargo.toml"
    - "pyproject.toml"
    - ".xcodeproj"
  duplicate_action: "QUARANTINE" # QUARANTINE | SKIP
  conflict_resolution: "APPEND_COUNTER" # APPEND_COUNTER | SKIP
---

# PARA-JD 하이브리드 폴더 정리 코어 알고리즘 (v1.3)

이 문서는 PC 폴더 정리 앱(FolderPilot)이 참조하는 **범용 최상위 정책 및 실행 엔진 명세서**입니다.  
특정 업무·도메인 규칙은 코어 문서에서 완전히 분리하여 `profile_imports`에 지정된 외부 YAML 프로필로 로드합니다.

## 1. 핵심 설계 철학

1. **PARA (실행 가능성 우선):** 파일을 형식이 아닌 *목적과 시급성*(`10`~`40`)에 따라 분류합니다.
2. **Johnny.Decimal (고정 주소 및 얕은 깊이):** 모든 번호형 폴더는 반드시 **`"숫자. 폴더네임"`** 형태를 사용하며 최대 깊이는 **4단계**로 제한합니다. 번호가 부여되지 않은 항목은 **`30. Resources/99. Etc`**로 취합합니다.
3. **관심사의 분리 (Core vs Profile):** 코어는 파이프라인 순서와 안전장치만 정의하고, 도메인별 키워드·규격 분류는 외부 프로필 YAML이 담당합니다.
4. **안전한 파일명 보존 (Opt-in Renaming):** 버전 맥락 손실을 막기 위해 원본 파일명 보존(`preserve_original_filename: true`)을 기본값으로 하며, EXIF 사진·영수증 등 `rename_template`이 명시된 규칙에만 선택적으로 리네이밍을 적용합니다.

---

## 2. 마스터 디렉터리 트리 (Target Taxonomy)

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
      - "12. Personal_Active"     # 진행 중인 개인 프로젝트

  20. Areas:
    purpose: "마감일은 없으나 지속적으로 관리해야 하는 삶의 책임 영역"
    subfolders:
      - "21. Finance_Tax"         # 영수증, 급여명세서, 세금, 계약서, 은행 서류
      - "22. Health_Medical"      # 건강검진, 처방전, 보험 서류
      - "23. Career_Admin"        # 이력서, 신분증 사본, 증명서, 자격증
      - "24. Media_Personal"      # 개인 사진 및 영상 (YYYY/MM 자동 생성)

  30. Resources:
    purpose: "향후 참고할 가치가 있는 관심 분야 자료, 규격 문서, 학습 데이터, 에셋"
    subfolders:
      - "31. Study_Docs"          # 논문, 규격, 기술 보고서, 매뉴얼
      - "32. Design_Assets"       # 폰트, 아이콘, 템플릿, 스톡 이미지
      - "33. Dev_Tech"            # 코드 스니펫, 아키텍처 문서, 기술 자료
      - "34. Screenshots_Clips"   # 웹 스크랩, 화면 캡처
      - "99. Etc"                 # Johnny.Decimal 미부여 항목 최종 취합

  40. Archive:
    purpose: "완료된 프로젝트, 비활성 장기 보관 파일"
    subfolders:
      - "41. Completed_Projects"  # 완료·이관된 항목
      - "42. Old_Backups"         # 구버전 백업 및 오래된 아카이브

  90. System_Quarantine:
    purpose: "중복 파일 및 삭제 예정 파일의 안전한 임시 격리소 (14일 후 비우기)"
```

---

## 3. 5단계 하이브리드 의사결정 파이프라인

앱은 대상 파일 $f$ 에 대해 반드시 아래의 **우선순위(Stage 1 → Stage 4)** 순서대로 평가합니다.  
핵심 변경점은 **포괄 확장자 규칙을 Stage 2에서 제거하고 Stage 3.5(Post-AI Fallback)로 내린 것**입니다.

### Stage 1: 안전 필터링 및 중복 제거 (Pre-Filter & Dedup)
1. **보호 경로 제외:** `never_touch_patterns` 해당 파일 및 시스템/숨김 속성은 즉시 `SKIP`.
2. **프로젝트 단위 보호 (Atomic Folder Rule):** `atomic_folder_markers` 중 하나라도 포함된 폴더는 내부 파일을 흩어놓지 않고 폴더 전체를 단일 단위로 취급.
3. **3단계 중복 탐지:** 크기(Size) 동일 → 앞/뒤 4KB 샘플 해시 동일 → `BLAKE3` 전체 해시 동일 시 중복 확정. 사본은 `90. System_Quarantine`으로 이동.

### Stage 2: 결정론적 고속 규칙 (Deterministic Fast-Path)
AI 호출 없이 메타데이터, 파일명(`filename_regex`), **본문 앞부분 텍스트(`content_regex`)**만으로 100% 확실한 항목만 분류합니다.  
외부 도메인 프로필(`profile_imports`)의 `fast_path_rules`가 코어 규칙보다 먼저 평가됩니다.

```yaml
# [MACHINE_READABLE_CORE_RULES]
core_fast_path_rules:
  - id: "C01_Installers"
    match:
      extensions: [".exe", ".msi", ".dmg", ".pkg", ".deb", ".AppImage"]
    action:
      target: "00. Inbox/00.02. Installers_Temp"

  - id: "C02_Personal_Photos_EXIF"
    match:
      extensions: [".jpg", ".jpeg", ".heic", ".raw", ".dng", ".mp4", ".mov"]
      has_exif_date: true
    action:
      target: "20. Areas/24. Media_Personal/{exif.year}/{exif.month}"
      rename_template: "{exif.year}-{exif.month}-{exif.day}_{exif.time}_{orig_name}"

  - id: "C03_Screenshots"
    match:
      extensions: [".png", ".jpg"]
      filename_regex: "(?i)(screenshot|스크린샷|화면\\s?캡처|capture|snip)"
    action:
      target: "30. Resources/34. Screenshots_Clips/{mtime.year}-{mtime.month}"

  - id: "C04_Finance_Keywords"
    match:
      extensions: [".pdf", ".xlsx", ".csv"]
      filename_regex: "(?i)(영수증|청구서|명세서|세금계산서|invoice|receipt|tax|statement)"
      content_regex: "(?i)(세금계산서|사업자등록번호|공급가액|청구금액|total\\s+due|invoice\\s+no)"
      content_scan_pages: 2
      match_mode: "ANY" # filename_regex OR content_regex
    action:
      target: "20. Areas/21. Finance_Tax/{mtime.year}"
      rename_template: "{mtime.year}-{mtime.month}-{mtime.day}_{orig_name}"

  - id: "C05_Design_Assets"
    match:
      extensions: [".ttf", ".otf", ".woff2", ".fig", ".psd", ".ai", ".svg"]
    action:
      target: "30. Resources/32. Design_Assets"
```

### Stage 3: 로컬 AI 시맨틱 분류 (Semantic Fallback)
Stage 2에 매칭되지 않은 문서(`.pdf`, `.docx`, `.hwpx`, `.hwp`, `.pptx`, `.xlsx`, `.md`, `.txt`) 및 일반 이미지는 **확장자 버킷으로 보내기 전에 반드시 AI 시맨틱 분류를 거칩니다.**

* **입력 컨텍스트:** 파일명, 확장자, 수정일, 본문 앞부분(최대 2,500자), 코어 `taxonomy`, 그리고 활성 프로필의 `ai_domain_hints`.
* **판단 기준 (Decision Heuristic):**
  1. 현재 진행 중인 업무/기획/검토/절차서 초안인가? → `10. Projects/11. Work_Active`
  2. 세금·계약·건강·신분·생활 관리 증빙인가? → `20. Areas`
  3. 참고용 규격/분석/매뉴얼/학습 문서인가? → `30. Resources/31. Study_Docs` (세부 경로는 Stage 3.5 확장자 버킷 및 동적 클러스터링 적용)
  4. 완료된 과거 기록·종료된 프로젝트인가? → `40. Archive/41. Completed_Projects`
* **안전 임계치:** `confidence < 0.78`이면 `00. Inbox/00.01. Needs_Review`로 라우팅.

### Stage 3.5: 후순위 확장자 버킷 & 동적 클러스터링 (Post-AI Fallback & Clustering)
AI가 `30. Resources/31. Study_Docs`로 판별했거나, 확장자별 정리가 필요한 참고 문서에 한해 **프로필의 `post_ai_fallback_rules`와 `dynamic_grouping` 정책**을 적용합니다.

```yaml
# [MACHINE_READABLE_CLUSTERING_SPEC]
dynamic_grouping_defaults:
  enabled: true
  min_cluster_size: 2          # 동일 접두사 또는 동일 주제가 2개 이상일 때만 하위 폴더 생성
  max_depth_from_bucket: 1     # 예: PDF/맛집 (1단계까지만 하위 생성)
  strategy: "PREFIX_OR_TAG"    # 파일명 앞 토큰(구분자 _, -, 공백) 또는 AI 추출 태그 기준
  ignore_tokens: ["최종", "수정", "초안", "draft", "copy", "rev", "v1", "v2"]
```

### Stage 4: 자동 수명 주기 및 노화 정책 (Lifecycle & Aging)
1. **임시 파일 정리:** `00. Inbox/00.02. Installers_Temp` 내 생성 후 **30일 경과** → `90. System_Quarantine` 이동 제안.
2. **프로젝트 자동 아카이빙:** `10. Projects` 내 하위 폴더 전체의 최근 수정일(`mtime`)이 **90일 이상 경과** → `40. Archive/41. Completed_Projects/{year}/` 이동 제안.
3. **격리소 비우기:** `90. System_Quarantine` 내 이동 후 **14일 경과** → 영구 삭제 승인 요청.

---

## 4. 표준 파일명 및 폴더명 정규화 규칙

1. **Johnny.Decimal 폴더명 강제:** 모든 번호형 폴더는 `숫자. 폴더네임`으로 정규화하며, 무번호 폴더는 `30. Resources/99. Etc`로 취합합니다.
2. **안전한 리네이밍:** `preserve_original_filename: true`가 기본이며, `rename_template`이 명시된 규칙에서만 날짜 접두사(`YYYY-MM-DD_`)를 부여합니다.
3. **OS 호환 문자 정제:** `\ / : * ? " < > |` 문자는 `_`로 치환하고, 연속된 언더바(`___`)는 단일 `_`로 축소합니다.