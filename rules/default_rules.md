---
schema_version: "1.0"
algorithm_name: "YPFolderPilot-Default-TSY-LDA-NTM"
description: "YPFolderPilot 기본 내장 규칙 명세 — 주제별 → 서브 주제별 → 연도별 3단계 계층, 코퍼스 핵심 키워드 통합(Stage 0.5), 순수 Rust LDA+NTM 토픽 모델링"
max_folder_depth: 3
ai_policy:
  confidence_threshold: 0.72
  fallback_folder: "00. Resources"
---

# YPFolderPilot 기본 내장 규칙 (`default_rules.md`)

이 문서는 별도의 `.md` 규칙 파일을 선택하지 않았을 때 **YPFolderPilot**이 기본으로 적용하는 내장 분류 규칙을 그대로 문서화한 파일입니다.
이 파일을 **설정 → 사용자 정리 규칙 파일 (.md)**에서 직접 선택하거나 복사·수정해 나만의 규칙으로 확장할 수 있습니다.

> **주의:** 이 파일은 간편 규칙 포맷(`## 기본 정책`, `## 형식명 접두사`, `## 주제 키워드`, `## 확장자 형식 폴더`)을 사용합니다.

## 기본 정책

- group_by_format: false
- min_group_size: 2

*(참고: 필요하면 `max_top_level_topics: 10`처럼 최상위 분류 주제 수 제한을 추가할 수 있습니다. 비워두면 설정 화면의 값을 따르며, 둘 다 비어 있으면 제한 없이 분류합니다.)*

## 기본 폴더 구조 (`주제별 → 서브 주제별 → 연도별`)

파일 포맷(`PDF`, `Markdown` 등)이 아니라 **업무 주제 → 서브 주제 → 연도(`mtime.year`)** 3단계로 정리합니다.

```text
00. Resources/                     # 단독·미분류·주제 수 제한 초과 항목
01. 기술 및 규격/
  KEPIC/
    2025/
  IEEE/
    2026/
02. 업무리스트/                    # Stage 0.5 코퍼스 핵심 키워드 통합 예시
  영업팀/
    2025/
  보안점검/
    2026/
03. 이력서 및 경력/
  포트폴리오/
    2025/
  일반/
    2026/
```

- **빈 번호 순차 채우기(Gap-fill):** 루트 폴더에 기존 `98. ...` 같은 높은 번호 폴더가 있어도 사용 중인 번호만 건너뛰고 `01.`, `02.`, ... (2자리)부터 부여합니다.
- **확장자 서브 주제 제외:** `.png`, `png`, `.pdf`, `docx` 등 파일 확장자 키워드는 서브 주제 폴더명으로 선택되지 않으며, 의미 있는 보조 키워드가 없으면 `일반`으로 배치됩니다.
- **최소 묶음 규칙(`min_group_size: 2`):** 상위 주제 단위로 2개 이상 모인 경우에만 주제 폴더를 생성하고 단독 항목은 `00. Resources/`로 이동합니다.

## 형식명 접두사

- IEEE -> IEEE
- KEPIC, ENB, END, ENE, EME, QAP -> KEPIC
- IEC -> IEC
- ISO -> ISO
- ANSI -> ANSI
- ASME -> ASME
- ASTM -> ASTM
- NFPA -> NFPA
- NEMA -> NEMA
- NUREG -> NUREG
- EPRI -> EPRI
- KEPCO -> KEPCO
- KHNP -> KHNP
- KINS -> KINS
- RFC -> RFC
- KS -> KS

*(반복되는 일반 대문자 코드 접두사 `SOP-101`, `SOP-102` 등도 2개 이상 등장 시 `문서 코드/<접두사>/<연도>`로 자동 통합됩니다.)*

## 주제 키워드

내장 `taxonomy.default.json`의 **23개 목적 기반 주제**입니다.

- 이력서 및 경력: 이력서, 자기소개서, 자소서, 경력기술서, 경력사항, 경력, 포트폴리오, 면접, 채용, 입사지원, 입사, 지원서, 추천서, 직무수행계획서, 이직, resume, cv, portfolio, coverletter, career, interview, recruitment, hiring, applicant
- 증명서 및 행정: 증명서, 재직증명서, 경력증명서, 졸업증명서, 성적증명서, 가족관계, 등본, 초본, 주민등록, 사업자등록증, 통장사본, 신분증, 원천징수, 신청서, 확인서, 여권, 인감, certificate, transcript, registration, passport
- 인사 및 업무: 연차, 휴가, 근태, 인사평가, 인사, 출장, 품의서, 기안, 결재, 사직서, 근로계약, 복무, payroll, appraisal, vacation, attendance, onboarding
- 건강 및 의료: 건강검진, 검진결과, 진단서, 처방전, 진료비, 병원, 의료, 실비, 보험청구, 보험, medical, clinic, hospital, health, insurance, prescription
- 여행 및 생활: 여행, 항공권, 탑승권, 숙소, 호텔, 예약확인, 일정표, 바우처, travel, flight, hotel, itinerary, booking, reservation, ticket, voucher
- 부동산 및 주거: 임대차, 전세, 월세, 등기부, 부동산, 아파트, 관리비, 매매계약, 청약, lease, rent, housing, apartment, mortgage
- 발표 및 슬라이드: 발표자료, 발표, 슬라이드, 피치덱, 강연, presentation, slide, deck, keynote, pitch
- 프로젝트 및 기획: 요구사항, 로드맵, 기능명세, 화면설계, 스토리보드, 프로젝트, 마일스톤, 추진계획, roadmap, milestone, sprint, backlog, prd, requirement
- 영업 및 마케팅: 마케팅, 홍보, 캠페인, 브로슈어, 카탈로그, 영업, 거래처, 고객사, 제안요청, rfp, marketing, sales, campaign, brochure, client, customer
- 임베디드 리눅스: 임베디드, 리눅스, 커널, 드라이버, 디바이스, linux, kernel, driver, devicetree, dts, dtsi, uboot, yocto, buildroot, rootfs, gpio, i2c, spi
- 하드웨어 설계: 하드웨어, 회로, 회로도, 설계, 보드, hardware, pcb, schematic, gerber, bom, capacitor, resistor, inductor, voltage, power, circuit, kicad, altium, datasheet
- 펌웨어 및 MCU: 펌웨어, 부트로더, firmware, stm32, esp32, nrf52, mcu, rtos, freertos, bootloader, uart, pwm, adc
- 소프트웨어 개발: 아키텍처, 개발, 코드, 데이터베이스, rust, cargo, python, typescript, javascript, react, api, backend, frontend, compiler, algorithm, architecture, database, sqlite, pipeline, software, docker, kubernetes
- 보고서 및 기획: 보고서, 결과보고, 주간보고, 월간보고, 분기보고, 실적보고, 현황보고, 제안서, 기획서, 계획서, 분석보고, 전략, 동향, report, quarterly, annual, summary, review, proposal, analysis, plan
- 회의록 및 메모: 회의록, 미팅록, 회의자료, 회의, 안건, 메모, 정리노트, meeting, minutes, agenda, memo, notes
- 재무 및 회계: 영수증, 견적서, 발주서, 청구서, 세금계산서, 거래명세, 급여명세, 연말정산, 부가세, 법인카드, 지출결의, 세금, 급여, 명세서, 예산, 정산, 회계, 결산, invoice, receipt, budget, expense, tax, accounting, salary, quote, billing, statement, ledger
- 매뉴얼 및 가이드: 매뉴얼, 가이드, 설명서, 사양서, 지침서, 규정, 편람, manual, guide, handbook, tutorial, specification, spec
- 교육 및 학습: 강의, 교재, 과제, 리포트, 논문, 학위, 스터디, 세미나, 자격증, 시험, 기출, 교육, 수업, lecture, course, study, syllabus, assignment, thesis, paper, exam, textbook, quiz
- 계약 및 법무: 계약서, 협약서, 합의서, 약정서, 약관, 비밀유지, 보안서약, 동의서, 위임장, 특허, 법무, contract, agreement, nda, license, policy, terms, patent
- 데이터 및 분석: 데이터셋, 통계, 벤치마크, 실험결과, 대시보드, dataset, analytics, statistics, metrics, benchmark, experiment, dashboard
- 디자인 및 미디어: 사진, 스크린샷, 캡처, 시안, 로고, 포스터, 영상, 이미지, screenshot, mockup, wireframe, poster, banner, logo, design
- 설치 파일 및 프로그램: 설치파일, 설치프로그램, installer, setup
- 압축 및 백업: 아카이브, 압축파일, archive, backup

## 확장자 형식 폴더

*(기본 모드에서는 `group_by_format: false`이므로 파일 포맷으로 최상위 폴더를 나누지 않습니다. 형식별 묶기가 필요할 때만 `group_by_format: true`로 변경해 사용하세요.)*

- PDF: pdf
- Markdown: md, markdown
- Word: doc, docx, hwp, hwpx
- Excel: xls, xlsx, csv
- PowerPoint: ppt, pptx
- Text: txt
- Images: png, jpg, jpeg, gif, bmp, webp, svg, heic, tif, tiff
- Videos: mp4, mov, avi, mkv, wmv, webm
- Audio: mp3, wav, m4a, flac, ogg
- Code: c, h, cpp, hpp, cc, rs, py, js, ts, tsx, jsx, java, go, dts, dtsi, ko, sql, sh, ps1
- Data: json, yaml, yml, toml, xml, ini, html, htm
- Archives: zip, 7z, rar, tar, gz, bz2, xz
- Installers: exe, msi, msix, dmg, pkg, apk

## 내장 분류 알고리즘 파이프라인 (요약)

1. **기존 구조 판별 (`SmartUnit` · Option C):**
   - 프로젝트 마커(`.git`, `Cargo.toml`, `package.json` 등) 및 이미 `<주제>/<YYYY>` / `<주제>/<서브주제>/<YYYY>` 구조를 갖춘 폴더는 `AtomicFolder`로 그대로 보존합니다.
   - 범용 덤프 폴더(`Downloads`, `새 폴더`, `00. Resources` 등)가 아닌 `<상위주제>/<서브주제>/파일` 구조의 파일은 상위 주제·서브 주제를 공통 상속하고 연도(`YYYY`)만 정렬합니다.
2. **Stage 0 — 표준 규격 / 코드 접두사 통합:** `IEEE`, `KEPIC`, `IEC`, `ISO` 등 표준 규격 및 반복 대문자 코드 접두사 우선 묶기.
3. **Stage 0.5 — 코퍼스 파일명 핵심 키워드 통합:** 전체 파일명에서 반복되는 의미 있는 키워드(`DF >= 2`, 한글 3자 이상 / 영문 4자 이상, 불용어·확장자·숫자·버전 제외)와 복합명사 부분 문자열 일치(예: `주간업무리스트` → `업무리스트`)를 탐지해 동일 최상위 폴더로 통합하고, 보조 키워드를 Level 2 서브 폴더로 배치.
4. **Stage 1 — Seed Taxonomy 매칭:** 위 23개 주제를 파일명(3.0)·제목(2.5)·상위 폴더(1.5)·본문(1.0) 가중치로 매칭.
5. **Stage 2a — TF-IDF 코사인 유사도 & Same-Stem 클러스터링:** 동일 파일명 줄기 및 코사인 유사도(`>= 0.38`) 문서 묶기.
6. **Stage 2b — 순수 Rust 내장 LDA + NTM 앙상블 토픽 모델링 (기본 ON):**
   - **LDA (Collapsed Gibbs Sampling, 35회)** + **NTM (ProdLDA 스타일 softmax 오토인코더, 25 epoch)**, 고정 시드(`SplitMix64`)로 100% 결정론적 실행.
   - 코사인 정렬 후 `0.5 * theta_lda + 0.5 * theta_ntm` 융합, 사후 확률 `>= 0.45`, 문서 `>= 2`개인 잠재 주제 자동 생성.
7. **안전 가드:**
   - 신뢰도 임계값: `High >= 0.72`, `Medium >= 0.45` (`Medium`은 미리보기에서 검토 필요 배지 표시).
   - 최상위 주제 수 제한(`max_top_level_topics`) 적용 시 파일 수 내림차순 상위 `N`개만 유지하고 초과 항목은 `TOPIC_LIMIT_EXCEEDED` 경고와 함께 `00. Resources/`로 이동.
   - `.env`에 유효한 `GEMINI_API_KEY`가 있고 사용자가 동의한 경우에만 불확실 항목의 파일명과 상위 키워드(최대 10개, 본문 원문 제외)로 보조 분류 수행.
