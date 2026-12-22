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
  strip_redundant_suffixes: ["최종", "진짜최종", "final", "FINAL", "v_final", "복사본", "copy"]
ai_policy:
  confidence_threshold: 0.78
  fallback_folder: "00. 받은파일/00.01. 검토필요"
  unnumbered_fallback_folder: "00. 받은파일/00.01. 검토필요"
  preserve_original_filename: false
topic_model_policy:
  enabled: true
  models: ["LDA", "NTM"]
  ensemble_weights:
    lda: 0.45
    ntm: 0.55
  topic_count: 18
  mapped_office_topics: 9
  confidence_threshold: 0.78
  margin_threshold: 0.12
  min_document_tokens: 30
  deterministic_seed: 42
  offline_only: true
safety_policy:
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

## LDA·NTM 주제 모델링 분류

파일명 고속 규칙으로 확정되지 않은 문서는 **LDA(Latent Dirichlet Allocation)**와 **NTM(Neural Topic Model)**을 함께 사용해 주제를 추정합니다. 두 모델은 서로 대체 관계가 아니라, LDA의 해석 가능한 단어 분포와 NTM의 문맥·의미 표현을 결합하는 앙상블로 사용합니다.

### 적용 순서

1. **고속 규칙 우선**: 파일명 키워드, 규격 코드, 확장자로 주제가 확실하면 LDA·NTM을 실행하지 않고 `주제/연도`로 확정합니다.
2. **텍스트 추출**: PDF, DOCX, HWPX, XLSX, PPTX, MD, TXT에서 제목, 파일명, 본문 앞부분, 표 제목, 핵심 키워드를 추출합니다.
3. **전처리**: 한국어 형태소 또는 문자 n-gram 토큰화, 영문 소문자화, 숫자·날짜 정규화, 불용어 제거, 규격 코드 보존을 적용합니다. `IEEE`, `KEPIC`, `ENB`, `QAP` 같은 코드는 일반 단어와 분리해 별도 토큰으로 유지합니다.
4. **LDA 추론**: 문서별 주제 분포 `theta_LDA`와 주제별 단어 분포 `phi`를 계산합니다. 상위 단어와 주제 확률을 미리보기에 표시해 사람이 분류 근거를 확인할 수 있게 합니다.
5. **NTM 추론**: Bag-of-Words 또는 TF-IDF 입력을 인코더에 넣어 문서별 주제 분포 `theta_NTM`을 계산합니다. 동의어, 약어, 문맥상 유사한 표현을 LDA보다 유연하게 반영합니다.
6. **앙상블**: 두 분포를 고정된 사무 주제 9개로 매핑한 뒤 가중합합니다.

```text
P(topic | document)
  = 0.45 × P_LDA(topic | document)
  + 0.55 × P_NTM(topic | document)
```

7. **연도 결정**: 주제가 확정되면 파일 수정일 연도를 붙여 최종 경로를 `주제/{mtime.year}`로 만듭니다. 파일명에 명시된 연도와 수정일 연도가 다르면 미리보기에서 경고합니다.
8. **검토필요 처리**: 아래 조건 중 하나라도 해당하면 자동 확정하지 않고 `00. 받은파일/00.01. 검토필요`로 보냅니다.
   - 앙상블 최고 확률이 `0.78` 미만
   - 1위와 2위 주제의 확률 차이가 `0.12` 미만
   - LDA와 NTM의 1위 주제가 서로 다르고, 어느 한쪽도 압도적으로 높지 않음
   - 추출된 유효 토큰이 30개 미만
   - 암호화, 스캔 이미지, 손상 등으로 본문 텍스트를 충분히 추출하지 못함

### 잠재 주제와 사무 주제 매핑

모델 내부 잠재 주제 수는 기본 `18`개로 둡니다. 잠재 주제를 그대로 폴더로 만들지 않고, 학습 후 각 잠재 주제를 아래 고정 사무 주제 중 하나에 매핑합니다. 매핑은 모델 버전과 함께 저장하며, 실행 중 임의로 새 폴더를 만들지 않습니다.

| 고정 사무 주제 | 주로 대응하는 잠재 주제 예시 |
|---|---|
| `10. 회의기록` | 회의, 협의, 안건, 의사결정 |
| `20. 보고서_기획` | 보고, 기획, 제안, 발표 |
| `30. 계약_공문` | 계약, 협약, 공문, 법무 |
| `40. 재정_회계` | 예산, 지출, 정산, 세무 |
| `50. 인사_총무` | 인사, 근태, 복지, 총무 |
| `60. 품질_안전` | 품질, 감사, 검사, 안전 |
| `70. 기술_규격` | 규격, 표준, 설계, 시험 |
| `80. 교육_매뉴얼` | 교육, 강의, 매뉴얼, 안내 |
| `90. 기타업무` | 위 주제에 속하지 않는 일반 업무 |

### 학습과 모델 관리

- **오프라인 학습**: 문서 본문과 모델 학습 데이터는 외부로 전송하지 않습니다. 학습과 추론은 로컬에서 수행합니다.
- **초기 학습 데이터**: 이미 주제별로 정리된 기존 폴더를 약한 라벨로 사용하되, 파일명 고속 규칙으로 확정된 문서와 사용자가 미리보기에서 승인한 문서만 학습 후보로 삼습니다.
- **재현성**: LDA와 NTM 모두 고정 seed `42`를 사용하고, 토큰화 사전, 불용어 목록, 잠재 주제 매핑, 모델 버전을 함께 저장합니다.
- **모델 교체**: 새 모델은 기존 모델과 같은 검증 문서 집합에서 비교한 뒤에만 교체합니다. 교체 전후의 주제 매핑이 바뀌면 미리보기에서 변경 사항을 표시합니다.
- **점진적 개선**: 사용자가 미리보기에서 주제를 수정하면 그 결과를 피드백으로 기록합니다. 단, 한 번의 수정만으로 모델을 즉시 재학습하지 않고, 충분한 피드백이 쌓인 뒤 배치 재학습합니다.
- **드리프트 점검**: 최근 문서에서 검토필요 비율이 급증하거나 특정 주제 확률이 지속적으로 낮아지면 재학습 필요 상태를 표시합니다.

### 평가 기준

모델 품질은 단순 정확도만으로 판단하지 않습니다.

- **분류 성능**: 고정 사무 주제 기준 정확도, macro-F1, 주제별 precision/recall
- **주제 품질**: LDA·NTM 잠재 주제의 topic coherence와 상위 단어의 해석 가능성
- **확률 보정**: 높은 확률로 예측한 문서가 실제로 맞는 비율
- **운영 지표**: 검토필요 비율, 사용자 수정 비율, 주제별 오분류 사례
- **안전성**: 낮은 확률 문서를 자동 확정하지 않는지 여부

### 기계 판독용 주제 모델 설정

아래 블록은 앱 엔진이 LDA·NTM 파이프라인을 구현할 때 사용하는 설정 명세입니다. 현재 규칙 파서는 이 블록을 직접 실행하지 않으므로, 엔진에 LDA·NTM 추론 모듈이 연결되어야 실제로 동작합니다.

```yaml
# [MACHINE_READABLE_TOPIC_MODEL]
topic_model:
  enabled: true
  input:
    fields: ["filename", "title", "body_prefix", "table_titles", "keywords"]
    max_content_chars: 8000
    min_tokens: 30
    preserve_standard_codes: ["IEEE", "KEPIC", "ENB", "END", "ENE", "EME", "QAP", "IEC", "ISO", "KS", "NUREG", "EPRI", "KINS"]
  preprocessing:
    korean_tokenizer: "morphological_or_char_ngram"
    lowercase_english: true
    normalize_numbers_and_dates: true
    remove_stopwords: true
  lda:
    topic_count: 18
    alpha: 0.10
    beta: 0.01
    iterations: 500
    seed: 42
  ntm:
    topic_count: 18
    input: "bag_of_words_or_tfidf"
    encoder_hidden_dims: [256, 128]
    dropout: 0.20
    seed: 42
  ensemble:
    weights:
      lda: 0.45
      ntm: 0.55
    mapped_topics:
      - "10. 회의기록"
      - "20. 보고서_기획"
      - "30. 계약_공문"
      - "40. 재정_회계"
      - "50. 인사_총무"
      - "60. 품질_안전"
      - "70. 기술_규격"
      - "80. 교육_매뉴얼"
      - "90. 기타업무"
    confidence_threshold: 0.78
    margin_threshold: 0.12
    disagreement_policy: "needs_review"
  routing:
    target_template: "{topic}/{mtime.year}"
    fallback_folder: "00. 받은파일/00.01. 검토필요"
  training:
    offline_only: true
    use_user_approved_labels: true
    batch_retraining: true
    version_model_and_mapping_together: true
```


## 분류 판단 기준

1. 파일명에 주제 키워드가 있으면 고속 규칙으로 `주제/연도`에 넣습니다.
2. 파일명만으로 확정할 수 없는 문서는 LDA·NTM 앙상블로 주제를 추정하고, 확률과 1·2위 격차가 기준을 넘을 때만 `주제/연도`로 확정합니다.
3. 여러 주제가 겹치면 더 구체적인 주제를 우선합니다. 예를 들어 품질감사 보고서는 보고서가 아니라 품질_안전입니다.
4. 규격 코드는 주제 폴더 아래에 다시 KEPIC, IEEE 같은 폴더를 만들지 않고 모두 `70. 기술_규격/연도`에 모읍니다.
5. 짧은 규격 코드는 `_`, `-`, `.`, 공백 구분자 사이에 독립 코드로 있거나 파일명 맨 앞에서 시작할 때만 고속 규칙으로 잡습니다. `ENB-1234.pdf`, `IEC_61000.pdf`, `KS_C_8302.pdf`, `QAP_rev3.docx`는 분류되고, `weekend_report.pdf`, `tasks_2026.xlsx`, `isolation_test.pdf` 같은 일반 단어는 규격으로 오인하지 않습니다. 같은 이유로 `NDA`도 구분자 사이에 있을 때만 계약으로 잡아 `standard.pdf`, `agenda.pdf`, `calendar.pdf`가 계약 폴더로 가지 않습니다.
6. 주제를 확정할 수 없거나 LDA·NTM 앙상블 신뢰도가 `0.78`보다 낮으면 `00. 받은파일/00.01. 검토필요`에 둡니다.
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
- 파일명 키워드가 없는 문서는 LDA·NTM 앙상블이 주제를 추정하고, 엔진이 그 결과에 파일 수정일 연도를 결합해 `주제/{mtime.year}`로 제안해야 합니다.
- 이 문서만으로는 LDA·NTM이 실행되지 않습니다. YPFolderPilot 엔진에 로컬 LDA·NTM 추론 모듈, 모델 파일 로딩, 잠재 주제 매핑, 확률·격차 판정, 연도 결합 로직을 구현해야 합니다.
- 모델이 없거나 추론에 실패하면 임의로 분류하지 않고 고속 규칙 결과 또는 `00. 받은파일/00.01. 검토필요`로 폴백합니다.
