---
schema_version: "1.2"
algorithm_name: "Office-Topic-Year-LDA-NTM-KO"
description: "PARA를 사용하지 않고 사무 파일을 주제별 상위 폴더와 연도별 하위 폴더로 정리하며, 파일명 규칙으로 확정되지 않은 문서는 LDA와 NTM 주제 모델링 앙상블로 분류하는 한국어 규칙"
max_folder_depth: 2
naming_convention:
  date_format: "YYYY-MM-DD"
  separator: "_"
  johnny_decimal_format: "NN. 폴더이름"
  max_filename_length: 80
  preserve_original_filename: true
  opt_in_strip_suffixes: ["최종", "진짜최종", "final", "FINAL", "v_final", "복사본", "copy"]
ai_policy:
  confidence_threshold: 0.78
  fallback_folder: "00. 받은파일/00.01. 검토필요"
  unnumbered_fallback_folder: "00. 받은파일/00.01. 검토필요"
  max_content_chars: 2500
safety_policy:
  atomic_folder_markers: [".git", "package.json", "Cargo.toml", "pyproject.toml", ".xcodeproj", "*.app"]
  duplicate_action: "QUARANTINE"
  conflict_resolution: "APPEND_COUNTER"
  never_touch_patterns:
    - ".git/**"
    - "node_modules/**"
    - "*.app/**"
    - "Windows/**"
    - "Program Files*/**"
    - "AppData/**"
    - ".organizer_quarantine/**"
---

# 사무용 주제·연도 정리 규칙

이 규칙은 PARA의 진행 상태로 나누지 않습니다. **상위 폴더는 업무 주제, 그 아래 폴더는 연도**로 고정합니다.

```text
10. 회의기록/
  2025/
  2026/
20. 보고서_기획/
  2025/
  2026/
70. 기술_규격/
  2025/
  2026/
```

- 파일 형식(PDF, Word, Excel)으로 나누지 않습니다. 같은 주제와 연도의 파일은 함께 둡니다.
- 연도는 원칙적으로 파일 수정일(`mtime`)의 연도를 사용합니다.
- 파일명에 적힌 연도와 수정일 연도가 다르면 미리보기에서 확인합니다.
- 주제를 확정할 수 없는 파일은 억지로 넣지 않고 `00. 받은파일/00.01. 검토필요`에 둡니다.
- 폴더 깊이는 `주제/연도` 2단계까지만 사용합니다.

## 기본 정책

- group_by_format: false
- min_group_size: 1

## 주제 폴더

아래 taxonomy는 내용 기반 분류가 주제를 판단할 때 사용하는 주제 목록입니다. 실제 연도 폴더는 아래 고속 규칙의 `{mtime.year}`로 생성됩니다.

```yaml
# [MACHINE_READABLE_TAXONOMY]
taxonomy:
  00. 받은파일:
    purpose: "새로 받았거나 주제를 확정하지 못한 파일"
    subfolders:
      - "00.01. 검토필요"       # 미분류, 검토필요
      - "00.02. 설치파일_임시"  # 설치파일, 임시파일

  10. 회의기록:
    purpose: "회의와 협의 기록"
    subfolders:
      - "연도별"                # 회의록, 회의자료, 회의결과, 안건, 협의록, agenda, meeting, minutes

  20. 보고서_기획:
    purpose: "보고, 기획, 제안, 발표 자료"
    subfolders:
      - "연도별"                # 보고서, 기획서, 제안서, 계획서, 발표자료, 검토보고, report, proposal

  30. 계약_공문:
    purpose: "계약, 협약, 공문, 법률 관련 문서"
    subfolders:
      - "연도별"                # 계약서, 협약서, 합의서, 공문, 약관, 비밀유지, contract, agreement

  40. 재정_회계:
    purpose: "예산, 지출, 정산, 세무 자료"
    subfolders:
      - "연도별"                # 영수증, 청구서, 명세서, 세금계산서, 견적서, 정산, 예산, invoice, receipt, 세금

  50. 인사_총무:
    purpose: "인사, 근태, 복지, 총무 행정"
    subfolders:
      - "연도별"                # 인사, 채용, 근태, 휴가, 급여, 복지, 총무, 발령, 평가

  55. 이력서:
    purpose: "이력서, 포트폴리오, 자기소개서와 경력 자료"
    subfolders:
      - "연도별"                # 이력서, 포트폴리오, 자기소개서, 자소서, 경력기술서, resume, portfolio

  60. 품질_안전:
    purpose: "품질, 감사, 검사, 안전 관련 자료"
    subfolders:
      - "연도별"                # 품질감사, 품질, 감사, 검사, 점검, 안전, 시정조치, 부적합, audit, quality

  70. 기술_규격:
    purpose: "기술 규격, 표준, 설계와 시험 자료"
    subfolders:
      - "연도별"                # 규격, 표준, IEEE, KEPIC, NUREG, 보호계통, Cabinet, 기기사양서

  80. 교육_매뉴얼:
    purpose: "교육, 학습, 업무 매뉴얼과 안내서"
    subfolders:
      - "연도별"                # 교육, 강의, 교재, 매뉴얼, 사용설명서, 가이드, 안내서, manual

  90. 기타업무:
    purpose: "위 주제에 속하지 않는 일반 사무 자료"
    subfolders:
      - "연도별"                # 업무메모, 일반자료, 기타업무

  99. 격리삭제대기:
    purpose: "중복 파일과 삭제 후보의 임시 격리"
    subfolders:
      - "99.01. 중복삭제대기"   # 중복, 삭제대기, quarantine
```

## 주제·연도 고속 규칙

규칙은 위에서 아래 순서로 검사하고 처음 일치한 규칙만 적용합니다. 구체적인 주제를 먼저 검사해, 예를 들어 `품질감사_보고서`가 일반 보고서보다 `60. 품질_안전`으로 가게 합니다.

```yaml
# [MACHINE_READABLE_RULES]
rules:
  - id: "O01_Installers_Temp"
    match:
      extensions: [".exe", ".msi", ".dmg", ".pkg", ".deb", ".appimage"]
    action:
      target: "00. 받은파일/00.02. 설치파일_임시"

  - id: "O01b_Resume_Portfolio"
    match:
      extensions: [".pdf", ".doc", ".docx", ".hwp", ".hwpx", ".md", ".txt", ".xls", ".xlsx", ".csv", ".ppt", ".pptx", ".png", ".jpg", ".jpeg"]
      filename_regex: "(?i)(이력서|포트폴리오|자기소개서|자소서|경력기술서|resume|portfolio)"
    action:
      target: "55. 이력서/{mtime.year}"

  - id: "O02_Quality_Safety"
    match:
      extensions: [".pdf", ".doc", ".docx", ".hwp", ".hwpx", ".md", ".txt", ".xls", ".xlsx", ".csv", ".ppt", ".pptx"]
      filename_regex: "(?i)(품질감사|품질점검|안전점검|시정조치|부적합|감사결과|검사결과|audit|quality)"
    action:
      target: "60. 품질_안전/{mtime.year}"

  - id: "O03_Meetings"
    match:
      extensions: [".pdf", ".doc", ".docx", ".hwp", ".hwpx", ".md", ".txt", ".ppt", ".pptx"]
      filename_regex: "(?i)(회의록|회의자료|회의결과|협의록|안건|agenda|meeting|minutes)"
    action:
      target: "10. 회의기록/{mtime.year}"

  - id: "O04_Contracts_Official"
    match:
      extensions: [".pdf", ".doc", ".docx", ".hwp", ".hwpx", ".md", ".txt"]
      filename_regex: "(?i)(계약서|협약서|합의서|공문|비밀유지|약관|contract|agreement|_nda_|_nda-|_nda.|_nda |-nda_|-nda-|-nda.|-nda |.nda_|.nda-|.nda.|.nda | nda_| nda-| nda.| nda )"
    action:
      target: "30. 계약_공문/{mtime.year}"

  - id: "O05_Finance_Accounting"
    match:
      extensions: [".pdf", ".doc", ".docx", ".hwp", ".hwpx", ".xls", ".xlsx", ".csv"]
      filename_regex: "(?i)(영수증|청구서|명세서|세금계산서|견적서|정산서|예산서|invoice|receipt|statement)"
    action:
      target: "40. 재정_회계/{mtime.year}"

  - id: "O06_HR_GeneralAffairs"
    match:
      extensions: [".pdf", ".doc", ".docx", ".hwp", ".hwpx", ".xls", ".xlsx", ".csv"]
      filename_regex: "(?i)(인사발령|채용공고|근태|휴가신청|급여명세|복지|총무|인사평가)"
    action:
      target: "50. 인사_총무/{mtime.year}"

  - id: "O07_Technical_Standards_KEPIC"
    match:
      extensions: [".pdf", ".doc", ".docx", ".hwp", ".hwpx", ".md", ".markdown", ".xls", ".xlsx", ".ppt", ".pptx"]
      filename_regex: "(?i)(kepic|_enb_|_enb-|_enb.|_enb |-enb_|-enb-|-enb.|-enb |.enb_|.enb-|.enb.|.enb | enb_| enb-| enb.| enb |_end_|_end-|_end.|_end |-end_|-end-|-end.|-end |.end_|.end-|.end.|.end | end_| end-| end.| end |_ene_|_ene-|_ene.|_ene |-ene_|-ene-|-ene.|-ene |.ene_|.ene-|.ene.|.ene | ene_| ene-| ene.| ene |_eme_|_eme-|_eme.|_eme |-eme_|-eme-|-eme.|-eme |.eme_|.eme-|.eme.|.eme | eme_| eme-| eme.| eme |_qap_|_qap-|_qap.|_qap |-qap_|-qap-|-qap.|-qap |.qap_|.qap-|.qap.|.qap | qap_| qap-| qap.| qap |enb_|enb-|enb.|enb |qap_|qap-|qap.|qap |ene-0|ene-1|ene-2|ene-3|ene-4|ene-5|ene-6|ene-7|ene-8|ene-9|ene_0|ene_1|ene_2|ene_3|ene_4|ene_5|ene_6|ene_7|ene_8|ene_9|ene 0|ene 1|ene 2|ene 3|ene 4|ene 5|ene 6|ene 7|ene 8|ene 9|eme-0|eme-1|eme-2|eme-3|eme-4|eme-5|eme-6|eme-7|eme-8|eme-9|eme_0|eme_1|eme_2|eme_3|eme_4|eme_5|eme_6|eme_7|eme_8|eme_9|eme 0|eme 1|eme 2|eme 3|eme 4|eme 5|eme 6|eme 7|eme 8|eme 9|end-0|end-1|end-2|end-3|end-4|end-5|end-6|end-7|end-8|end-9|end_0|end_1|end_2|end_3|end_4|end_5|end_6|end_7|end_8|end_9|end 0|end 1|end 2|end 3|end 4|end 5|end 6|end 7|end 8|end 9|ene0|ene1|ene2|ene3|ene4|ene5|ene6|ene7|ene8|ene9|eme0|eme1|eme2|eme3|eme4|eme5|eme6|eme7|eme8|eme9|end0|end1|end2|end3|end4|end5|end6|end7|end8|end9)"
    action:
      target: "70. 기술_규격/{mtime.year}"

  - id: "O08_Technical_Standards_Named"
    match:
      extensions: [".pdf", ".doc", ".docx", ".hwp", ".hwpx", ".md", ".markdown", ".xls", ".xlsx", ".ppt", ".pptx"]
      filename_regex: "(?i)(ieee|nureg|_epri_|_epri-|_epri.|_epri |-epri_|-epri-|-epri.|-epri |.epri_|.epri-|.epri.|.epri | epri_| epri-| epri.| epri |_kins_|_kins-|_kins.|_kins |-kins_|-kins-|-kins.|-kins |.kins_|.kins-|.kins.|.kins | kins_| kins-| kins.| kins |epri_|epri-|epri.|epri |kins-0|kins-1|kins-2|kins-3|kins-4|kins-5|kins-6|kins-7|kins-8|kins-9|kins_0|kins_1|kins_2|kins_3|kins_4|kins_5|kins_6|kins_7|kins_8|kins_9|kins 0|kins 1|kins 2|kins 3|kins 4|kins 5|kins 6|kins 7|kins 8|kins 9|kins0|kins1|kins2|kins3|kins4|kins5|kins6|kins7|kins8|kins9|보호계통|cabinet|기기사양서)"
    action:
      target: "70. 기술_규격/{mtime.year}"

  - id: "O09_Technical_Standards_ShortCodes"
    match:
      extensions: [".pdf", ".doc", ".docx", ".hwp", ".hwpx", ".md", ".markdown", ".xls", ".xlsx", ".ppt", ".pptx"]
      filename_regex: "(?i)(_iec_|_iec-|_iec.|_iec |-iec_|-iec-|-iec.|-iec |.iec_|.iec-|.iec.|.iec | iec_| iec-| iec.| iec |_iso_|_iso-|_iso.|_iso |-iso_|-iso-|-iso.|-iso |.iso_|.iso-|.iso.|.iso | iso_| iso-| iso.| iso |_ks_|_ks-|_ks.|_ks |-ks_|-ks-|-ks.|-ks |.ks_|.ks-|.ks.|.ks | ks_| ks-| ks.| ks |iec_|iec-|iec.|iec |iso_|iso-|iso.|iso |ks_c|ks c)"
    action:
      target: "70. 기술_규격/{mtime.year}"

  - id: "O10_Education_Manuals"
    match:
      extensions: [".pdf", ".doc", ".docx", ".hwp", ".hwpx", ".md", ".txt", ".ppt", ".pptx"]
      filename_regex: "(?i)(교육자료|강의자료|교재|사용설명서|사용자매뉴얼|운영매뉴얼|업무가이드|manual|userguide)"
    action:
      target: "80. 교육_매뉴얼/{mtime.year}"

  - id: "O11_Reports_Planning"
    match:
      extensions: [".pdf", ".doc", ".docx", ".hwp", ".hwpx", ".md", ".txt", ".xls", ".xlsx", ".ppt", ".pptx"]
      filename_regex: "(?i)(보고서|기획서|제안서|계획서|발표자료|검토보고|report|proposal|presentation)"
    action:
      target: "20. 보고서_기획/{mtime.year}"

  - id: "O12_Screenshots"
    match:
      extensions: [".png", ".jpg", ".jpeg"]
      filename_regex: "(?i)(screenshot|스크린샷|화면캡처|capture|snip)"
    action:
      target: "90. 기타업무/{mtime.year}"
```

## LDA·NTM 주제 모델링 분류 (엔진 내장 동작)

YPFolderPilot 엔진에는 외부 ML 크레이트 없이 순수 Rust로 구현한 **LDA + NTM 앙상블이 이미 내장되어 기본 활성화**되어 있습니다. 이 규칙 파일이 모델을 새로 정의하거나 학습시키는 것이 아니며, 아래는 현재 엔진 동작에 맞춘 설명입니다.

### 적용 순서

1. **고속 규칙 우선**: 파일명 키워드, 규격 코드, 확장자로 주제가 확실하면 고속 규칙으로 `주제/연도`를 확정합니다.
2. **내용 기반 분류**: 파일명에 키워드가 없는 문서는 내용 기반 분류를 거칩니다. taxonomy 하위 폴더의 `"연도별"`은 엔진이 `{mtime.year}`로 정규화하므로, 내용 기반 결과에도 파일 수정일(또는 EXIF 촬영일) 연도가 자동 결합됩니다. 예: `10. 회의기록/2026`.
3. **LDA·NTM 잠재 주제 발견**: 미분류·미클러스터링 문서는 Stage 2b에서 LDA·NTM 앙상블로 잠재 주제를 발견합니다.
   - LDA: Collapsed Gibbs Sampling 35회 반복, 고정 시드(`SplitMix64`)로 문서-토픽(`theta`)·토픽-단어(`phi`) 분포를 결정론적으로 추정합니다.
   - NTM: 경량 ProdLDA 스타일 Bag-of-Words softmax 오토인코더(`tanh` 은닉층, L2 정규화)로 학습합니다.
   - 앙상블: LDA/NTM 토픽-단어 분포의 코사인 유사도로 토픽을 그리디 정렬한 뒤 `0.5 × theta_LDA + 0.5 × theta_NTM`으로 융합합니다.
   - 사후 확률 `0.45` 이상이고 최소 문서 수 `2`개 이상일 때 잠재 주제(`topic_model_<slug>`)를 생성합니다.
4. **사무 주제 정렬**: 발견된 토픽 키워드와 일치하는 Johnny.Decimal 폴더가 있으면 그 폴더로 정렬하고 연도를 치환합니다. 일치하는 폴더가 없으면 임의로 새 주제 폴더를 만들지 않고 `unnumbered_fallback_folder`인 `00. 받은파일/00.01. 검토필요`를 유지합니다.
5. **검토필요 처리**: 고속 규칙, 내용 기반 분류, LDA·NTM 어느 단계에서도 주제를 확정할 수 없으면 `00. 받은파일/00.01. 검토필요`에 두고 미리보기에서 사람이 확인합니다.

### 주의

- 앙상블 가중치, 반복 횟수, 사후 확률 기준은 엔진에 고정된 값이며 이 파일의 설정으로 바뀌지 않습니다.
- `ai_policy.confidence_threshold: 0.78`은 AI 시맨틱 분류의 신뢰도 기준입니다. LDA·NTM 잠재 주제 생성 기준(`0.45`, 최소 2개 문서)과는 별개입니다.
- 모델 학습과 추론은 로컬에서 오프라인으로 수행되며, 문서 본문은 외부로 전송되지 않습니다.

## 분류 판단 기준

1. 파일명에 주제 키워드가 있으면 고속 규칙으로 `주제/연도`에 넣습니다.
2. 파일명만으로 확정할 수 없는 문서는 내용 기반 분류와 엔진 내장 LDA·NTM 앙상블(0.5:0.5 융합, 사후 확률 0.45 이상·최소 2개 문서)을 거치며, taxonomy의 `"연도별"`은 수정일 연도로 자동 치환됩니다.
3. 여러 주제가 겹치면 더 구체적인 주제를 우선합니다. 예를 들어 품질감사 보고서는 보고서가 아니라 품질_안전입니다.
4. 규격 코드는 주제 폴더 아래에 다시 KEPIC, IEEE 같은 폴더를 만들지 않고 모두 `70. 기술_규격/연도`에 모읍니다.
5. 짧은 규격 코드는 `_`, `-`, `.`, 공백 구분자 사이에 독립 코드로 있거나 파일명 맨 앞에서 시작할 때만 고속 규칙으로 잡습니다. `ENB-1234.pdf`, `IEC_61000.pdf`, `KS_C_8302.pdf`, `QAP_rev3.docx`는 분류되고, `weekend_report.pdf`, `tasks_2026.xlsx`, `isolation_test.pdf` 같은 일반 단어는 규격으로 오인하지 않습니다. 같은 이유로 `NDA`도 구분자 사이에 있을 때만 계약으로 잡아 `standard.pdf`, `agenda.pdf`, `calendar.pdf`가 계약 폴더로 가지 않습니다.
6. 주제를 확정할 수 없으면 `00. 받은파일/00.01. 검토필요`에 둡니다. 이력서·포트폴리오 파일은 확장자와 무관하게 `55. 이력서/연도`로 통합합니다.
7. 완료 여부나 진행 상태로 폴더를 옮기지 않습니다. 오래된 파일도 원래 주제와 연도 폴더에 그대로 둡니다.

## 파일명 규칙

권장 형식은 `YYYY-MM-DD_주제_문서이름_v01.확장자`입니다.

```text
2026-12-21_품질감사_결과보고서_v01.docx
2026-12-21_연구소_회의록.md
2026-12-21_KEPIC_검토자료.pdf
```

- `최종`, `진짜최종`, `final`, `복사본` 대신 `v01`, `v02`를 사용합니다.
- Windows에서 사용할 수 없는 문자 `\ / : * ? " < > |`는 `_`로 바꿉니다.
- 같은 이름이 겹치면 기존 파일을 덮어쓰지 않고 `(1)`, `(2)`를 붙입니다.

## 안전 규칙

- 미리보기에서 승인하기 전에는 파일을 이동하지 않습니다.
- `.git`, `node_modules`, Windows 시스템 폴더와 앱 설치 폴더는 건드리지 않습니다.
- 프로젝트 폴더는 내부 파일을 흩어놓지 않고 하나의 단위로 취급합니다.
- 중복 파일은 바로 삭제하지 않고 `99. 격리삭제대기/99.01. 중복삭제대기`로 보냅니다.

## 적용 범위와 한계

- 파일명 키워드가 있는 사무 파일은 고속 규칙으로 `주제/연도`까지 확정됩니다.
- 파일명 키워드가 없는 문서도 내용 기반 분류 결과에 수정일 연도가 자동 결합되어 `주제/연도`로 제안됩니다. 리터럴 `"연도별"` 폴더가 생성되지 않습니다.
- LDA·NTM은 엔진에 내장되어 기본 활성화되어 있으므로 별도 추론 모듈 구현이 필요하지 않습니다. 다만 가중치·반복 횟수·사후 확률 기준은 이 파일로 조정할 수 없습니다.
- 발견된 잠재 주제가 고정 사무 주제와 일치하지 않으면 검토필요 폴더를 유지하므로, 새 주제가 반복해서 나타나면 taxonomy에 폴더를 추가하는 것을 검토하세요.
