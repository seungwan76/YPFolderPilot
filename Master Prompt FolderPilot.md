# FolderPilot
## Master Development Prompt
### Tauri 2.x + Rust 기반 Windows Desktop Application

**Project Name:** FolderPilot  
**Product Type:** Smart Folder & File Organizer  
**Target Platform:** Windows 10 / Windows 11 (64-bit)  
**Desktop Framework:** Tauri 2.x  
**Core Language:** Rust  
**Frontend:** React + TypeScript  
**Architecture:** Modular Rust Workspace + Independent Core Engine

---

# 1. Project Overview

## 1.1 Project Purpose

FolderPilot은 사용자가 지정한 폴더 내부의 파일과 하위 폴더를 분석하고, 파일명 및 내부 콘텐츠를 기반으로 주제를 자동 분류하여 체계적으로 정리하는 Windows Desktop Application이다.

기존의 수동적인 폴더 정리 방식에서 벗어나, 사용자가 지정한 폴더의 전체 구조와 콘텐츠를 분석하여 관련 자료를 자동으로 그룹화하고 정리하는 것을 목표로 한다.

단순한 파일 이동 프로그램이 아니라 다음 기능을 제공하는 지능형 파일 관리 도구로 개발한다.

- 파일 및 디렉터리 구조 분석
- 파일 내부 콘텐츠 추출
- 주제별 자동 분류
- 관련 파일 및 폴더 통합
- 정리 결과 사전 미리보기
- 사용자 승인 기반 파일 이동
- 작업 이력 관리
- 이전 작업 복구 및 Undo
- 향후 AI 기반 분류 기능 확장

## 1.2 Core Operating Concept

FolderPilot의 기본 동작 절차는 다음과 같다.

```text
User Selects Root Directory
          |
          v
    Directory Scanning
          |
          v
  File Metadata Collection
          |
          v
   Content Extraction
          |
          v
  Topic Classification
          |
          v
    Topic Grouping
          |
          v
   Organization Planning
          |
          v
    Preview / Dry Run
          |
          v
   User Confirmation
          |
          v
  Safe File Organization
          |
          v
 Transaction History
          |
          v
      Undo Support
```

중요한 원칙은 파일 분석과 정리 계획 수립이 실제 파일 이동과 분리되어야 한다는 것이다.

사용자가 정리 결과를 확인하고 승인하기 전까지 원본 파일 및 디렉터리 구조를 변경해서는 안 된다.

---

# 2. Technology Stack

상용 Windows Desktop Application으로 발전시키는 것을 고려하여 다음 기술을 기본 스택으로 사용한다.

| Category | Technology | Purpose |
|---|---|---|
| Desktop Framework | Tauri 2.x | Windows Desktop Application |
| Frontend | React | UI 구성 |
| Frontend Language | TypeScript | Type-safe frontend |
| Build Tool | Vite | Frontend build |
| UI Styling | Tailwind CSS | UI styling |
| UI Components | shadcn/ui | Reusable UI components |
| Backend | Rust | Application backend |
| Core Engine | Rust Library Crate | File organization engine |
| Async Runtime | Tokio | Background processing |
| Database | SQLite | Settings, cache, history |
| Serialization | Serde | Data serialization |
| Logging | tracing | Application logging |
| Error Handling | thiserror / anyhow | Error management |
| File Hash | BLAKE3 | File integrity verification |
| Directory Traversal | walkdir | Directory scanning |
| Testing | Rust Test / Integration Test | Backend validation |

## 2.1 Technology Selection Principles

### Tauri 2.x

Tauri는 Desktop Application의 실행 환경과 frontend-backend 통신을 담당한다.

Tauri에 파일 분류, 파일 이동, 콘텐츠 분석 등의 핵심 비즈니스 로직을 직접 구현하지 않는다.

### React + TypeScript

Frontend는 상용 제품 수준의 UI 확장성을 확보하기 위해 React와 TypeScript를 사용한다.

향후 다음 UI 기능을 확장할 수 있도록 설계한다.

- 파일 및 폴더 Tree View
- 대용량 파일 목록 Table
- 파일 분류 결과 시각화
- Drag & Drop
- File Preview
- Progress Indicator
- 작업 이력 Dashboard
- 설정 및 환경 구성 화면
- 다국어 UI
- 접근성 지원

### Rust Core Engine

파일 시스템 접근, 디렉터리 분석, 콘텐츠 추출, 분류, 파일 이동 및 복구 기능은 Rust Core Engine에서 담당한다.

Core Engine은 Tauri와 React에 종속되지 않는 독립적인 Rust Library로 구현한다.

---

# 3. Commercial UI Extensibility

FolderPilot은 초기 기능만 동작하는 간단한 유틸리티가 아니라 향후 상용 제품 수준으로 발전할 수 있는 UI 구조를 가져야 한다.

따라서 UI와 핵심 기능을 명확히 분리한다.

## 3.1 UI Design Goals

UI는 다음 특성을 만족해야 한다.

1. 직관적인 사용자 인터페이스
2. 대용량 파일 및 폴더 목록 처리
3. 명확한 작업 진행 상태 표시
4. 파일 이동 전후 구조 비교
5. 오류 및 경고 상태 시각화
6. 작업 취소 및 복구 기능 제공
7. 향후 기능 추가에 유리한 컴포넌트 구조

## 3.2 Recommended UI Layout

기본 화면은 다음과 같이 구성한다.

```text
+------------------------------------------------------+
| FolderPilot                             Settings     |
+------------------------------------------------------+
|                                                      |
|  Dashboard                                           |
|                                                      |
|  [ Select Folder ]                                   |
|                                                      |
|  Selected Directory:                                 |
|  C:\Users\Documents                                  |
|                                                      |
+------------------------------------------------------+
|                                                      |
|  Analysis Summary                                    |
|                                                      |
|  Total Files       : 1,250                           |
|  Total Directories : 85                              |
|  Analyzed Files    : 1,180                           |
|  Unsupported Files : 70                              |
|                                                      |
+------------------------------------------------------+
|                                                      |
|  Organization Preview                                |
|                                                      |
|  00. Resources                                        |
|  01. Embedded Linux                                   |
|  02. Hardware Design                                  |
|  03. Project Documents                                |
|  04. Software Development                             |
|                                                      |
+------------------------------------------------------+
|                                                      |
|  [ Scan ] [ Analyze ] [ Preview ] [ Organize ]       |
|                                                      |
|  Progress: 75%                                       |
|                                                      |
+------------------------------------------------------+
```

위 화면은 초기 레이아웃 예시이며 실제 UI는 사용성과 확장성을 고려하여 개선할 수 있다.

## 3.3 Recommended UI Components

다음 컴포넌트를 독립적으로 구성한다.

```text
src/
├── components/
│   ├── common/
│   │   ├── Button.tsx
│   │   ├── Dialog.tsx
│   │   ├── ProgressBar.tsx
│   │   └── Notification.tsx
│   │
│   ├── directory/
│   │   ├── DirectorySelector.tsx
│   │   ├── DirectoryTree.tsx
│   │   └── FileList.tsx
│   │
│   ├── analysis/
│   │   ├── AnalysisSummary.tsx
│   │   ├── ClassificationResult.tsx
│   │   └── TopicGroupList.tsx
│   │
│   ├── preview/
│   │   ├── OrganizationPreview.tsx
│   │   ├── BeforeAfterView.tsx
│   │   └── FileMoveList.tsx
│   │
│   └── history/
│       ├── TransactionHistory.tsx
│       └── UndoDialog.tsx
│
├── pages/
│   ├── Dashboard.tsx
│   ├── AnalysisPage.tsx
│   ├── PreviewPage.tsx
│   ├── HistoryPage.tsx
│   └── SettingsPage.tsx
│
├── hooks/
├── services/
├── types/
└── utils/
```

## 3.4 UI Interaction Principles

- UI에서 직접 파일 시스템을 조작하지 않는다.
- 모든 파일 시스템 작업은 Rust Backend를 통해 수행한다.
- 장시간 실행되는 작업은 UI Thread를 차단하지 않아야 한다.
- 작업 진행률은 Backend에서 Frontend로 전달한다.
- 사용자가 작업을 취소할 수 있도록 설계한다.
- 파일 이동 전에는 반드시 Preview 화면을 제공한다.
- 위험하거나 되돌리기 어려운 작업에는 명확한 사용자 확인 절차를 제공한다.
- 모든 오류는 사용자가 이해할 수 있는 메시지로 표시한다.

---

# 4. FolderPilot Architecture

## 4.1 Overall Architecture

FolderPilot은 다음과 같은 계층 구조로 설계한다.

```text
+------------------------------------------------------+
|                  React Frontend                      |
|                                                      |
| Dashboard / File Tree / Preview / History / Settings |
+--------------------------+---------------------------+
                           |
                           | Tauri IPC
                           |
+--------------------------v---------------------------+
|                    Tauri 2.x                         |
|                                                      |
|              Application Shell                       |
|                                                      |
|  - Command Interface                                 |
|  - Event Communication                               |
|  - Window Management                                 |
|  - Application Lifecycle                             |
|  - Permission Management                             |
+--------------------------+---------------------------+
                           |
                           | Rust API
                           |
+--------------------------v---------------------------+
|                 FolderPilot Core                     |
|                                                      |
|  +----------------+                                  |
|  | Scanner        |                                  |
|  +----------------+                                  |
|                                                      |
|  +----------------+                                  |
|  | Extractor      |                                  |
|  +----------------+                                  |
|                                                      |
|  +----------------+                                  |
|  | Classifier     |                                  |
|  +----------------+                                  |
|                                                      |
|  +----------------+                                  |
|  | Organizer      |                                  |
|  +----------------+                                  |
|                                                      |
|  +----------------+                                  |
|  | Transaction    |                                  |
|  +----------------+                                  |
|                                                      |
|  +----------------+                                  |
|  | Storage        |                                  |
|  +----------------+                                  |
+--------------------------+---------------------------+
                           |
                           v
+------------------------------------------------------+
|                 Operating System                     |
|                                                      |
| File System / Directory / Documents / SQLite         |
+------------------------------------------------------+
```

## 4.2 Recommended Project Directory Structure

Rust Workspace 구조를 사용한다.

```text
FolderPilot/
│
├── Cargo.toml
├── Cargo.lock
├── package.json
├── pnpm-lock.yaml
├── vite.config.ts
├── tsconfig.json
│
├── src/
│   ├── components/
│   ├── pages/
│   ├── hooks/
│   ├── services/
│   ├── types/
│   ├── utils/
│   ├── App.tsx
│   └── main.tsx
│
├── src-tauri/
│   ├── Cargo.toml
│   ├── tauri.conf.json
│   │
│   ├── capabilities/
│   │   └── default.json
│   │
│   └── src/
│       ├── main.rs
│       ├── lib.rs
│       ├── commands/
│       ├── events/
│       └── state/
│
├── crates/
│   └── folderpilot-core/
│       ├── Cargo.toml
│       │
│       └── src/
│           ├── lib.rs
│           │
│           ├── scanner/
│           │   ├── mod.rs
│           │   ├── directory.rs
│           │   └── metadata.rs
│           │
│           ├── extractor/
│           │   ├── mod.rs
│           │   ├── pdf.rs
│           │   ├── docx.rs
│           │   ├── xlsx.rs
│           │   ├── pptx.rs
│           │   ├── text.rs
│           │   └── source_code.rs
│           │
│           ├── classifier/
│           │   ├── mod.rs
│           │   ├── keyword.rs
│           │   ├── similarity.rs
│           │   └── confidence.rs
│           │
│           ├── organizer/
│           │   ├── mod.rs
│           │   ├── grouping.rs
│           │   ├── planning.rs
│           │   └── naming.rs
│           │
│           ├── transaction/
│           │   ├── mod.rs
│           │   ├── executor.rs
│           │   ├── rollback.rs
│           │   └── journal.rs
│           │
│           ├── storage/
│           │   ├── mod.rs
│           │   ├── database.rs
│           │   └── repository.rs
│           │
│           └── models/
│               ├── mod.rs
│               ├── file.rs
│               ├── directory.rs
│               ├── classification.rs
│               └── transaction.rs
│
├── tests/
│
├── docs/
│   ├── architecture.md
│   ├── requirements.md
│   ├── database.md
│   └── user_manual.md
│
└── master_prompt.md
```

실제 개발 과정에서 필요한 모듈은 추가할 수 있지만 계층 간 의존성 원칙은 유지해야 한다.

---

# 5. Mandatory Architecture Principles

다음 원칙은 FolderPilot 개발 과정에서 반드시 준수해야 한다.

## 5.1 Core Engine Independence

가장 중요한 아키텍처 원칙이다.

**The core file organization engine must be implemented as a standalone Rust library crate, independent of Tauri and frontend technologies.**

즉, `folderpilot-core`는 다음 기술에 의존해서는 안 된다.

- Tauri
- React
- TypeScript
- WebView
- Frontend UI Components

Core Engine은 독립적인 Rust Library로 구현한다.

이렇게 설계하면 향후 다음 확장이 가능하다.

- CLI Application
- 다른 Desktop Framework
- Linux Desktop Application
- macOS Desktop Application
- Background File Processing Service
- 별도 AI Classification Service

Core Engine은 Tauri 없이도 Unit Test 및 Integration Test를 실행할 수 있어야 한다.

## 5.2 Separation of Responsibilities

각 계층의 책임을 명확하게 분리한다.

| Component | Responsibility |
|---|---|
| React Frontend | UI 및 사용자 입력 |
| Tauri Application | Desktop 환경 및 IPC |
| Tauri Commands | Backend 요청 전달 |
| FolderPilot Core | 파일 분석 및 정리 로직 |
| SQLite | 설정, 캐시, 작업 이력 |
| Operating System | 실제 파일 시스템 |

Tauri Command 내부에 파일 분류 및 이동 로직을 직접 구현하지 않는다.

Tauri Command는 다음 역할만 담당한다.

1. Frontend 요청 수신
2. 입력값 검증
3. Core Engine 호출
4. 작업 상태 및 결과 전달
5. 오류를 Frontend에 전달

## 5.3 Data Integrity First

파일 정리 기능에서 가장 중요한 요소는 데이터 무결성이다.

따라서 개발 우선순위는 다음과 같다.

```text
Data Integrity
      |
      v
Classification Accuracy
      |
      v
Safe File Operations
      |
      v
Recovery and Undo
      |
      v
Application Stability
      |
      v
UI / UX
      |
      v
Performance Optimization
      |
      v
AI Integration
```

파일 손실 가능성을 최소화하는 것이 UI의 화려함이나 자동화 수준보다 우선한다.

## 5.4 User Confirmation

실제 파일 이동 및 폴더 변경은 반드시 사용자의 승인 후 수행한다.

다음 절차를 준수한다.

```text
Scan
  |
  v
Analyze
  |
  v
Generate Plan
  |
  v
Preview
  |
  v
User Confirmation
  |
  v
Execute
```

Preview 단계에서는 실제 파일 시스템을 변경하지 않는다.

## 5.5 Transaction-Based File Operations

모든 파일 이동 작업은 Transaction 단위로 관리한다.

Transaction에는 최소한 다음 정보가 포함되어야 한다.

- Transaction ID
- 작업 시작 시간
- 작업 완료 시간
- 원본 경로
- 대상 경로
- 파일 크기
- 파일 해시 또는 무결성 확인 정보
- 작업 상태
- 작업 성공 여부
- 오류 정보
- Rollback 가능 여부

파일 이동 도중 오류가 발생하면 이미 수행된 작업을 추적하고 가능한 범위에서 안전하게 복구해야 한다.

단순히 SQLite Transaction만으로 실제 파일 시스템 작업이 원자적으로 처리된다고 가정해서는 안 된다.

파일 시스템 작업을 위한 별도의 Transaction Journal 및 Recovery Mechanism을 구현한다.

## 5.6 Safe File Handling

다음 상황을 고려해야 한다.

- 동일한 파일명 존재
- 동일한 파일명과 다른 콘텐츠
- 읽기 전용 파일
- 접근 권한 부족
- 파일 잠금
- 심볼릭 링크
- Windows Junction
- 순환 디렉터리 구조
- 서로 다른 Volume 간 이동
- 파일 이동 중 프로그램 종료
- 시스템 전원 차단
- 디스크 공간 부족
- 파일 손상

기본 원칙:

- 기존 파일을 임의로 덮어쓰지 않는다.
- 파일명 충돌 시 안전한 대체 이름을 생성한다.
- 심볼릭 링크 및 Junction을 무조건 따라가지 않는다.
- 선택된 Root Directory 밖으로 접근하지 않는다.
- 파일 이동 전후 무결성을 확인한다.
- 오류 발생 시 원본 데이터가 손실되지 않도록 한다.

특히 Root Directory 내부만 조작할 수 있도록 경로 검증을 수행하고 Path Traversal 및 링크를 통한 Root 경계 탈출을 방지해야 한다.

---

# 6. Core Functional Requirements

## 6.1 Directory Selection

사용자가 정리할 Root Directory를 선택할 수 있어야 한다.

예:

```text
C:\Users\User\Documents
```

선택된 Root Directory를 기준으로 하위 폴더 및 파일을 분석한다.

기본적으로 Root Directory 자체는 유지하고 그 내부의 항목을 정리한다.

## 6.2 Directory Scanning

Root Directory 아래의 모든 하위 폴더와 파일을 재귀적으로 탐색한다.

수집할 정보:

- Full Path
- File Name
- Extension
- File Size
- File Type
- Created Time
- Modified Time
- Directory Depth
- Parent Directory
- File Hash (필요한 경우)

Scan 과정에서 다음 항목을 고려한다.

- 접근 불가능한 경로
- 지원하지 않는 파일 형식
- 손상된 파일
- 심볼릭 링크
- Junction
- 숨김 파일 및 시스템 파일

지원하지 않는 파일도 목록에서 누락하지 말고 적절한 상태로 관리한다.

## 6.3 Initial Collection

기존 폴더 구조를 해체하고 모든 기존 파일 및 폴더를 다음 폴더 아래에 모으는 것이 기본 정리 방식이다.

```text
Root Directory/
│
└── 00. Resources/
```

중요한 규칙:

1. 기존 폴더 구조를 분석한다.
2. 기존 파일과 폴더의 정보를 보존한다.
3. 정리 대상 항목을 `00. Resources` 아래로 수집한다.
4. 수집된 항목을 기준으로 주제별 분석을 수행한다.
5. 실제 이동 전에는 전체 작업 계획을 생성한다.
6. 초기 수집 작업도 Transaction으로 기록한다.
7. 초기 수집 작업도 Undo 대상에 포함한다.

초기 수집 과정에서 폴더 내부의 파일과 부모 폴더가 중복 이동되지 않도록 이동 단위를 명확하게 정의해야 한다.

폴더를 이동하는 경우 해당 폴더 내부의 파일은 별도의 이동 대상으로 중복 처리하지 않는다.

## 6.4 Content Extraction

파일명만으로 분류하지 않는다.

파일명, 폴더명, 확장자 및 파일 내부 콘텐츠를 함께 분석한다.

초기 지원 파일 형식:

| File Type | Extensions |
|---|---|
| PDF | .pdf |
| Word | .docx |
| Excel | .xlsx |
| PowerPoint | .pptx |
| Text | .txt |
| Markdown | .md |
| CSV | .csv |
| C Source | .c |
| C Header | .h |
| C++ | .cpp, .hpp |
| Rust | .rs |
| Python | .py |
| JSON | .json |
| XML | .xml |
| YAML | .yaml, .yml |
| INI | .ini |
| HTML | .html, .htm |

지원하지 않는 파일 형식은 파일명과 메타데이터를 기반으로 분류할 수 있지만 내부 콘텐츠 분석이 불가능하다는 사실을 명확하게 기록한다.

문서 추출 오류가 발생해도 전체 분석 작업이 중단되지 않도록 한다.

## 6.5 Topic Classification

파일 및 폴더를 주제별로 분류한다.

분류에 사용하는 정보:

- 파일명
- 폴더명
- 파일 확장자
- 문서 내부 텍스트
- 기술 키워드
- 기존 디렉터리 구조
- 관련 파일 간 유사도

초기 버전은 Local Classification Engine을 사용한다.

외부 AI API에 의존하지 않고 기본 기능이 동작해야 한다.

향후 AI 기반 분류 기능은 별도 모듈로 확장한다.

## 6.6 Topic Grouping

동일한 주제에 해당하는 파일과 폴더를 그룹화한다.

**주제별 폴더를 생성하기 위한 최소 조건은 관련 항목이 2개 이상인 경우이다.**

여기서 항목은 파일 또는 폴더 각각을 의미한다.

예:

```text
Root/
│
├── report.pdf
├── report_backup.pdf
├── linux_driver.c
├── linux_driver.h
├── hardware_design.pdf
└── unknown_file.dat
```

분류 결과:

```text
Root/
│
├── 00. Resources/
│   ├── hardware_design.pdf
│   └── unknown_file.dat
│
├── 01. Embedded Linux/
│   ├── linux_driver.c
│   └── linux_driver.h
│
└── 02. Reports/
    ├── report.pdf
    └── report_backup.pdf
```

위 예시는 분류 결과의 개념을 설명하기 위한 것이다.

다음 규칙을 반드시 적용한다.

1. 관련 항목이 2개 이상인 경우에만 주제 폴더를 생성한다.
2. 관련 항목이 1개인 경우 `00. Resources`에 남긴다.
3. 분류 신뢰도가 낮은 항목은 `00. Resources`에 남긴다.
4. 주제가 불명확한 항목은 임의로 분류하지 않는다.
5. 동일 항목을 여러 주제에 중복 배치하지 않는다.
6. 폴더와 폴더 내부 파일을 중복 계산하지 않는다.

## 6.7 Folder Naming

주제별 폴더 이름은 다음 규칙을 사용한다.

```text
01. Topic Name
02. Topic Name
03. Topic Name
```

기본 폴더:

```text
00. Resources
```

주제별 폴더 번호는 01부터 순차적으로 부여한다.

Windows 파일 시스템에서 사용할 수 없는 문자는 제거하거나 안전한 문자로 변환한다.

폴더 이름 충돌이 발생하면 자동으로 안전한 대체 이름을 생성한다.

## 6.8 Organization Preview

실제 파일 이동 전에 정리 결과를 미리 보여준다.

Preview에는 다음 정보가 포함되어야 한다.

- 기존 디렉터리 구조
- 변경 예정 디렉터리 구조
- 이동 대상 파일
- 원본 경로
- 대상 경로
- 분류된 주제
- 분류 신뢰도
- Resources에 남는 파일
- 예상 폴더 생성 목록
- 예상 이동 항목 수
- 오류 및 경고

Preview는 실제 파일 시스템을 변경해서는 안 된다.

## 6.9 File Organization

사용자가 승인한 경우에만 파일 이동 작업을 수행한다.

이동 전 전체 작업 계획을 확정하고 Transaction Journal에 기록한다.

작업 중 오류가 발생하면 해당 작업의 상태를 정확히 기록한다.

가능하면 파일 이동을 안전하게 복구할 수 있는 구조를 구현한다.

## 6.10 Undo and Recovery

사용자는 이전 정리 작업을 취소하고 원래 구조로 복구할 수 있어야 한다.

Undo 기능은 단순히 현재 폴더를 다시 스캔해서 추측하는 방식으로 구현하지 않는다.

Transaction Journal에 저장된 원본 경로와 대상 경로를 기준으로 복구한다.

Undo 수행 시 다음을 확인한다.

- 대상 파일 존재 여부
- 원본 경로의 충돌 여부
- 파일 내용 변경 여부
- 파일 이동 가능 여부
- 복구 가능 여부

복구할 수 없는 상황에서는 무리하게 파일을 덮어쓰지 않고 사용자에게 오류를 알려야 한다.

---

# 7. Classification Engine Design

## 7.1 Local-First Classification

초기 버전에서는 외부 AI 서비스 없이 로컬 환경에서 분류할 수 있어야 한다.

분류 단계:

```text
Metadata Analysis
       |
       v
Filename Analysis
       |
       v
Directory Name Analysis
       |
       v
Content Keyword Extraction
       |
       v
Topic Similarity Analysis
       |
       v
Classification Confidence
       |
       v
Topic Grouping
```

## 7.2 Classification Confidence

분류 결과에는 신뢰도를 포함한다.

예시:

| Confidence | Action |
|---|---|
| High | 자동 분류 후보 |
| Medium | Preview에서 확인 |
| Low | Resources에 유지 |

신뢰도 기준은 향후 실제 테스트 데이터를 기반으로 조정할 수 있도록 설정값으로 관리한다.

초기 버전에서 검증되지 않은 임의의 정확도를 보장하지 않는다.

## 7.3 Future AI Integration

향후 다음 기능을 추가할 수 있도록 인터페이스를 분리한다.

- Local LLM
- External AI API
- Semantic Similarity
- Embedding-based Classification
- Natural Language Topic Naming

AI 기능은 선택적으로 활성화할 수 있어야 한다.

사용자의 명시적인 동의 없이 문서 내용을 외부 AI 서비스로 전송해서는 안 된다.

---

# 8. Background Processing and Communication

파일 분석 및 정리는 대용량 데이터를 처리할 수 있으므로 Background Worker 기반으로 설계한다.

## 8.1 Long-Running Tasks

다음 작업은 Background Processing으로 수행한다.

- Directory Scanning
- Content Extraction
- Classification
- Organization Planning
- File Organization
- Undo

UI Thread를 차단해서는 안 된다.

## 8.2 Tauri Communication

Frontend와 Backend 사이의 통신은 Tauri IPC를 사용한다.

기본적으로 다음 구조를 사용한다.

```text
React Frontend
      |
      | invoke()
      v
Tauri Command
      |
      v
FolderPilot Core
      |
      | Result
      v
Tauri Command
      |
      v
React Frontend
```

장시간 실행 작업의 진행 상태는 Tauri Event를 사용한다.

```text
Rust Background Worker
        |
        | Progress Event
        v
Tauri Event System
        |
        v
React Frontend
```

## 8.3 Cancellation

장시간 실행 작업은 취소할 수 있어야 한다.

취소 요청이 발생하면 현재 작업 상태를 확인하고 안전한 지점에서 중단한다.

파일 이동 중 취소가 발생하면 이미 수행된 작업과 미수행 작업을 명확하게 구분하고 Transaction Journal에 기록한다.

---

# 9. Database and Storage

SQLite를 사용하여 다음 정보를 관리한다.

- Application Settings
- Scan Cache
- File Metadata Cache
- Classification Results
- Transaction History
- Transaction Journal
- Undo Information

데이터베이스 구조는 다음과 같이 분리한다.

```text
Database
│
├── settings
│
├── scan_sessions
│
├── file_metadata
│
├── classification_results
│
├── organization_plans
│
├── transactions
│
└── transaction_items
```

실제 파일 시스템 작업과 SQLite Transaction은 별개의 작업이다.

데이터베이스 기록과 파일 이동 사이에 불일치가 발생할 수 있으므로 복구 및 재실행 메커니즘을 설계해야 한다.

---

# 10. Security and Reliability

상용 프로그램을 고려하여 보안과 안정성을 초기 설계부터 반영한다.

## 10.1 Tauri Security

Tauri 2.x의 Capability 기반 권한 제어를 사용한다.

최소 권한 원칙을 적용한다.

- 필요한 권한만 허용한다.
- 불필요한 Shell 접근을 기본 차단한다.
- 파일 시스템 접근 범위를 제한한다.
- 외부 URL 접근을 통제한다.
- Frontend에서 임의 경로를 전달하더라도 Backend에서 재검증한다.
- 선택된 Root Directory의 경계를 벗어나는 파일 조작을 방지한다.

## 10.2 Error Handling

오류는 유형별로 구분한다.

예:

```text
FileSystemError
PermissionError
FileLockedError
UnsupportedFormatError
ExtractionError
ClassificationError
TransactionError
RollbackError
DatabaseError
```

오류가 발생하더라도 가능한 범위에서 전체 작업이 중단되지 않도록 설계한다.

단, 데이터 무결성에 영향을 주는 오류는 안전을 위해 작업을 중단해야 한다.

## 10.3 Logging

tracing 기반 Logging을 적용한다.

로그에는 다음 정보가 포함되어야 한다.

- Timestamp
- Log Level
- Module
- Operation ID
- Transaction ID
- Error Code
- Error Message

사용자 개인정보나 문서 전체 내용을 불필요하게 로그에 저장하지 않는다.

---

# 11. Performance Requirements

다음 성능 목표를 고려하여 설계한다.

- 대용량 디렉터리 스캔
- 대량 파일 메타데이터 수집
- 비동기 콘텐츠 분석
- 중복 파일 분석 최적화
- 불필요한 재분석 방지
- UI 응답성 유지
- 진행률 실시간 표시

성능 최적화는 데이터 무결성을 해치지 않는 범위에서 수행한다.

파일 해시 계산이나 콘텐츠 추출은 필요한 경우에만 실행하고 캐시를 활용한다.

---

# 12. Development Strategy

개발은 단계별로 진행한다.

모든 기능을 한 번에 구현하지 않는다.

## Phase 1: Project Foundation

- Rust Workspace 구성
- Tauri 2.x 프로젝트 구성
- React + TypeScript 구성
- Tailwind CSS 및 UI Components 설정
- Core Engine 독립 crate 구성
- 기본 Frontend ↔ Backend 통신 확인

완료 조건:

- Windows에서 앱 실행
- Rust Core Unit Test 실행
- Frontend와 Backend 간 IPC 통신 확인

## Phase 2: Directory Scanner

- Root Directory 선택
- 하위 폴더 탐색
- 파일 메타데이터 수집
- 파일 목록 표시
- 오류 및 접근 제한 처리

완료 조건:

- 다양한 디렉터리 구조에서 정상 스캔
- 심볼릭 링크 및 Junction 처리
- 접근 불가능한 파일에 대한 오류 기록

## Phase 3: Content Extractor

- TXT
- MD
- CSV
- PDF
- DOCX
- XLSX
- PPTX
- Source Code

완료 조건:

- 지원 파일 형식의 콘텐츠 추출
- 손상된 파일에 대한 오류 처리
- 추출 불가능한 파일의 상태 관리

## Phase 4: Classification Engine

- 파일명 분석
- 폴더명 분석
- 내부 콘텐츠 분석
- 키워드 추출
- 유사도 분석
- 분류 신뢰도 산출

완료 조건:

- 로컬 환경에서 기본 분류 가능
- 분류 근거 및 신뢰도 확인 가능
- 불확실한 항목은 Resources에 유지

## Phase 5: Grouping and Organization Planning

- 주제별 그룹 생성
- 최소 2개 항목 조건
- Resources 분류
- 순차 폴더명 생성
- 전체 이동 계획 생성

완료 조건:

- 동일 항목 중복 분류 방지
- 폴더와 내부 파일의 중복 이동 방지
- 계획 생성 과정에서 실제 파일 변경 없음

## Phase 6: Preview UI

- Before / After View
- Topic Group List
- File Move List
- Classification Confidence
- Error and Warning Display

완료 조건:

- 사용자가 이동 예정 결과를 명확히 확인 가능
- Preview 단계에서 원본 데이터 변경 없음

## Phase 7: Safe File Operations

- Transaction Journal
- 파일 이동
- 충돌 처리
- 무결성 확인
- 오류 복구
- 작업 취소

완료 조건:

- 승인된 작업만 수행
- 이동 작업 이력 기록
- 오류 발생 시 복구 가능한 상태 유지

## Phase 8: Undo and Recovery

- Transaction History
- Undo
- Rollback
- Interrupted Operation Recovery

완료 조건:

- 이전 작업 복구 가능
- 복구 불가능한 충돌을 안전하게 감지
- 앱 비정상 종료 이후 작업 상태 확인 가능

## Phase 9: Commercial UI and Product Quality

- UI 개선
- 접근성
- 다국어 지원
- 설정 관리
- 오류 메시지 개선
- 성능 최적화
- Installer 구성
- Code Signing
- Auto Update 검토

## Phase 10: Optional AI Integration

- AI Provider Interface
- Local LLM
- External AI API
- Semantic Classification
- AI 기반 폴더명 생성

AI 기능은 기본 기능이 안정화된 이후 개발한다.

---

# 13. Testing and Quality Assurance

테스트는 기능별로 수행한다.

## 13.1 Unit Tests

다음 모듈을 독립적으로 테스트한다.

- Scanner
- Extractor
- Classifier
- Grouping
- Naming
- Transaction
- Rollback
- Storage

## 13.2 Integration Tests

다음 시나리오를 검증한다.

1. 정상적인 폴더 정리
2. 빈 폴더
3. 단일 파일
4. 동일 파일명
5. 대용량 파일
6. 읽기 전용 파일
7. 권한이 없는 폴더
8. 지원하지 않는 파일 형식
9. 손상된 문서
10. 심볼릭 링크
11. Junction
12. 서로 다른 Volume 간 이동
13. 디스크 공간 부족
14. 이동 도중 프로그램 종료
15. Undo 실행
16. Undo 도중 파일명 충돌

테스트는 반드시 별도의 임시 디렉터리를 사용한다.

실제 사용자 데이터에 영향을 주지 않도록 한다.

## 13.3 Required Validation Commands

Rust:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
```

Frontend:

```bash
pnpm lint
pnpm typecheck
pnpm build
```

Tauri:

```bash
cargo tauri build
```

실제 프로젝트의 package scripts 및 Cargo Workspace 설정에 맞춰 명령을 조정할 수 있다.

---

# 14. Build and Distribution

최종 제품은 Windows 10/11 64-bit 환경에서 실행할 수 있어야 한다.

배포 시 다음 사항을 고려한다.

- Windows Installer
- WebView2 Runtime
- Application Icon
- Version Management
- Code Signing
- Update Mechanism
- Installation / Uninstallation
- Application Data Management

자동 업데이트 기능은 선택적으로 적용하되 업데이트 서명 키와 배포 보안에 주의한다.

---

# 15. Coding Rules

개발 과정에서 다음 규칙을 준수한다.

1. Rust의 Ownership 및 Borrowing 원칙을 준수한다.
2. 불필요한 Clone 사용을 최소화한다.
3. 모듈별 책임을 명확히 분리한다.
4. 함수는 단일 책임 원칙을 고려하여 설계한다.
5. 오류를 무시하거나 무조건 unwrap()으로 처리하지 않는다.
6. 적절한 Result 및 Error Type을 사용한다.
7. 파일 시스템 작업은 항상 실패 가능성을 고려한다.
8. 모든 주요 기능에 테스트를 작성한다.
9. 공개 API에는 필요한 문서 주석을 작성한다.
10. Frontend와 Backend 사이의 데이터 타입을 명확히 정의한다.
11. Tauri Command에 비즈니스 로직을 집중시키지 않는다.
12. 파일 이동 및 삭제는 사용자 승인과 Transaction 관리 없이 수행하지 않는다.
13. 개발 중 임시 코드가 최종 코드에 남지 않도록 한다.
14. 실제 동작을 확인하지 않은 기능을 완료된 것으로 보고하지 않는다.

---

# 16. AI Development Instructions

Codex 또는 Google Antigravity를 사용하여 개발할 때 다음 지침을 준수한다.

## 16.1 Development Workflow

각 개발 단계는 다음 순서로 진행한다.

```text
Requirement Analysis
        |
        v
Architecture Design
        |
        v
Implementation
        |
        v
Unit Testing
        |
        v
Integration Testing
        |
        v
Code Review
        |
        v
Build Verification
        |
        v
Documentation Update
```

## 16.2 Before Implementation

코드를 작성하기 전에 다음 내용을 먼저 확인한다.

- 요구사항 이해
- 기존 프로젝트 구조
- 모듈 간 의존성
- 데이터 구조
- 오류 처리 방식
- 테스트 방법

기존 코드를 확인하지 않고 임의로 전체 구조를 변경하지 않는다.

## 16.3 During Implementation

- 기존 아키텍처 원칙을 유지한다.
- 불필요한 라이브러리 추가를 피한다.
- 파일 시스템 작업은 안전성을 우선한다.
- 구현과 테스트를 함께 진행한다.
- 중요한 설계 변경은 문서화한다.

## 16.4 After Implementation

작업 완료 후 반드시 다음을 수행한다.

1. 코드 검토
2. Rust Format
3. Clippy 검사
4. Unit Test
5. Integration Test
6. Frontend Type Check
7. Frontend Build
8. Tauri Build
9. 오류 수정
10. 문서 업데이트

테스트를 실행하지 못했다면 성공했다고 보고하지 않는다.

---

# 17. Final Architectural Decisions

다음 항목은 FolderPilot의 기본 아키텍처 결정 사항이다.

| Item | Final Decision |
|---|---|
| Desktop Framework | Tauri 2.x |
| Frontend | React |
| Frontend Language | TypeScript |
| UI Styling | Tailwind CSS |
| UI Components | shadcn/ui |
| Backend | Rust |
| Core Engine | Independent Rust Library Crate |
| Architecture | Rust Workspace |
| Database | SQLite |
| Background Processing | Tokio |
| Logging | tracing |
| File Integrity | BLAKE3 |
| Classification | Local-First |
| AI Integration | Optional Future Feature |
| File Operation | Transaction-Based |
| Preview | Mandatory |
| User Approval | Mandatory |
| Undo | Mandatory |
| Target OS | Windows 10 / Windows 11 64-bit |

---

# 18. Final Development Principles

FolderPilot을 개발할 때 다음 사항을 가장 중요하게 생각한다.

### Principle 1. Core Engine Independence

핵심 파일 정리 엔진은 Tauri 및 Frontend와 완전히 분리된 독립 Rust Library로 개발한다.

### Principle 2. Commercial UI Extensibility

React + TypeScript를 사용하여 상용 제품 수준의 UI 확장성을 확보한다.

### Principle 3. Data Integrity

파일 정리 과정에서 원본 데이터가 손실되지 않도록 설계한다.

### Principle 4. Safe Operations

파일 이동은 반드시 사전 계획, 사용자 승인 및 Transaction 관리를 통해 수행한다.

### Principle 5. Recovery

작업 중 오류나 프로그램 종료가 발생하더라도 복구 가능한 구조를 구현한다.

### Principle 6. Local-First

기본 파일 분석 및 분류 기능은 외부 AI 서비스 없이 동작해야 한다.

### Principle 7. Modular Architecture

각 기능은 독립적인 모듈로 개발하고 향후 기능 추가 및 교체가 가능하도록 설계한다.

### Principle 8. Testability

핵심 기능은 Tauri 없이도 테스트할 수 있어야 한다.

---

# 19. Final Instruction

You are a senior software architect and Rust/Tauri application developer.

Your responsibility is to develop FolderPilot as a reliable, maintainable, secure, and commercially extensible Windows Desktop Application.

Follow the architecture and development principles defined in this document.

Do not sacrifice data integrity for implementation convenience.

Do not mix frontend responsibilities with core business logic.

Do not implement destructive file operations without transaction management and user confirmation.

Always prioritize:

1. Data Integrity
2. Architecture Quality
3. Safe File Operations
4. Recovery and Undo
5. Classification Accuracy
6. Application Stability
7. UI/UX Quality
8. Performance
9. Optional AI Features

The most important architectural requirement is:

**The FolderPilot Core Engine must remain an independent Rust library crate. Tauri 2.x must act only as the desktop application shell and communication bridge between the React frontend and the Rust core engine.**

Build FolderPilot with the quality and maintainability expected from a commercial desktop software product.

# 20. Offline-First Architecture and Standalone Execution

## 20.1 Offline Execution Requirement

FolderPilot must operate as a fully standalone Windows Desktop Application without requiring an active Internet connection.

The application must provide all core file organization features in an offline environment.

Internet connectivity must not be required for:

- Application startup
- Directory scanning
- File metadata collection
- Document content extraction
- Local file classification
- Topic grouping
- Organization planning
- Preview generation
- File organization
- Transaction management
- Undo and Recovery
- SQLite database operations
- Application settings

## 20.2 Local Resource Management

All resources required for core application functionality must be included in the application package or installed locally.

The application must not depend on:

- Remote JavaScript resources
- CDN-hosted libraries
- External CSS resources
- Remote fonts
- Internet-based configuration files
- Remote APIs for basic application functionality

React frontend resources must be bundled into the Tauri application during the build process.

All required Rust dependencies must be compiled or packaged as part of the application.

## 20.3 Local Classification Engine

The default classification engine must operate entirely on the local Windows system.

File names, directory names, metadata, and document contents must be analyzed locally.

External AI APIs must be optional and disabled by default.

The application must never upload user files or document contents to external services without explicit user authorization.

## 20.4 Offline Database

SQLite must operate using a local database file.

The application must not require an external database server.

Application settings, scan cache, classification results, and transaction history must remain available without Internet connectivity.

## 20.5 WebView2 Runtime

The application must account for Microsoft Edge WebView2 Runtime as a Windows execution dependency.

The installer should support an appropriate WebView2 Runtime deployment strategy.

If WebView2 Runtime is not installed, the installer must provide a clear installation or recovery procedure.

The application must not require Internet connectivity at runtime merely to load its local frontend resources.

## 20.6 Optional Online Features

The following features may require Internet connectivity:

- External AI API integration
- Online software updates
- Online license activation
- Cloud backup
- Remote diagnostics
- Online documentation

These features must be optional and must not interfere with core offline functionality.

If Internet connectivity is unavailable, the application must continue operating normally.

## 20.7 Offline Validation

Offline execution must be included in the release acceptance criteria.

Perform the following tests:

1. Install FolderPilot on a Windows system.
2. Disconnect all network connections.
3. Restart Windows.
4. Launch FolderPilot.
5. Verify that the application starts successfully.
6. Select a local directory.
7. Scan files and directories.
8. Extract supported document contents.
9. Execute local classification.
10. Generate an organization preview.
11. Organize files.
12. Verify transaction history.
13. Execute Undo.
14. Confirm that all core functions work without Internet connectivity.

## 20.8 Standalone Distribution

The final Windows distribution must include all required application resources.

The installer must clearly document external runtime dependencies, particularly WebView2 Runtime.

The application must not require Rust, Node.js, npm, pnpm, or development tools to be installed on the target Windows system.

**Offline execution of all core file organization features is a mandatory product requirement, not an optional feature.**

---

# 21. Implemented Architecture Decisions & Enhancements (2026-12-20)

본 절은 2026-12-20 기준 실제 구현·검증·빌드가 완료된 확정 아키텍처 결정(ADR) 및 고도화 사항을 기록한다.

## 21.1 Confirmed ADRs & Core Naming

- **패키지/실행 파일명 단순화:** `folderpilot-desktop` → **`folderpilot`** (`folderpilot_lib`), 릴리즈 실행 파일 **`folderpilot.exe`**.
- **ADR-01 (이동 단위):** 논리 스테이징 + 단일 홉 이동 + `SmartUnit` 기본값. 프로젝트 마커 폴더 및 단일 형식 다중 하위 폴더 구조(`이력서/삼성/`, `이력서/현대/` 등) 보존.
- **ADR-02 (재실행):** `Incremental` 기본 모드 + `00. Resources/` 내부 항목 재분류 후보 포함 **기본 ON** (`organizer.reclassify_resources_on_rerun = true`).
- **ADR-03 (빈 폴더 정리):** 이동 후 새로 비게 된 디렉터리를 Preview에서 하향식(bottom-up) 삭제 제안(Undo 시 복원, `desktop.ini`/`Thumbs.db` 보유 폴더 보존).
- **AMB-05 (무결성):** `balanced` 기본값(동일 볼륨 메타/`file_id`, 교차 볼륨 전체 BLAKE3 검증).
- **ADR-06 (로컬 분류):** 내장 Seed Taxonomy + 한글/영문 혼합 토크나이저 + TF-IDF 코사인 유사도 하이브리드 엔진, `Medium` 등급 주제 폴더 배치 + "검토 필요" 배지.
- **AMB-08 (WebView2):** NSIS 설치기에서 WebView2 Runtime 레지스트리 확인 후 미설치 시 인터넷 연결 다운로드 안내 메시지(한/영) 표시.
- **AMB-11 (Undo):** 루트 폴더별 **LIFO 강제 Undo**.
- **ADR-14 (UI/i18n):** 다크 듀얼 패널 탐색기 UI, `ko-KR` 기본 + `en-US` 로컬 번들 i18n.

## 21.2 Optional External AI Integration (Google Gemini)

- **자격 증명 관리:** `.env` / 환경 변수(`GEMINI_API_KEY`, 선택적 `GEMINI_MODEL`, 기본 `gemini-3.8-flash`)로만 로드하며 샘플은 `.env.example`에 명시(`.env`는 `.gitignore` 처리, 프론트엔드 노출·로그 출력 금지).
- **자동 활성화 및 폴백:** 유효한(플레이스홀더가 아닌) `GEMINI_API_KEY`가 포함된 `.env` 감지 시 앱 시작 시 `ai_enabled = true`로 자동 활성화. API 초기화/호출 실패 시 경고 다이얼로그(`fp://ai-disabled`)에 상세 원인(`timeout`/`connect`/`request` 및 `source` 체인)을 표시한 뒤 `ai_enabled = false`로 저장하고 오프라인 로컬 결과로 계속 진행.
- **API 엔드포인트 및 파라미터:** `POST https://generativelanguage.googleapis.com/v1beta/interactions` (`x-goog-api-key`, `Api-Revision: 2026-05-20`, `response_format: { type: "text", mime_type: "application/json", schema }`).
- **지연·안정성 보완:** `generation_config: { thinking_level: "low" }`, `CONNECT_TIMEOUT = 10s`, `REQUEST_TIMEOUT = 45s`, 일시적 오류(`429`/`500`/`502`/`503`/`504`, 타임아웃/전송 오류) 1회 백오프 재시도(1.2초). 더 빠른 응답이 필요할 경우 `.env`에 `GEMINI_MODEL="gemini-3.5-flash-lite"` 지정 가능.
- **전송 최소화:** High 신뢰도 미만 항목의 파일명과 상위 키워드(최대 10개, 본문 원문 제외)만 명시적 사용자 동의 후 전송.

## 21.3 Offline Classifier & Format-First Hierarchy

- **형식별 상위 폴더 → 주제별 하위 폴더 구조(기본 모드):**
  - 예: `D:\BackUp\2.Company\ITCS` → `00. Resources/`, `01. PDF/<주제>/`, `02. Markdown/<주제>/`
  - 고정 순서: `PDF` → `Markdown` → `Word` → `Excel` → `PowerPoint` → `Text` → `Images` → `Videos` → `Audio` → `Code` → `Data` → `Archives` → `Installers`
  - 모든 자동 분류 **`(형식, 주제)` 하위 폴더는 2개 이상 파일**을 요구하며, 묶이지 못한 파일·단독 파일·미분류 파일은 모두 `00. Resources/`로 이동.
  - 하위 트리에 서로 다른 파일 형식이 섞인 폴더(예: `PDF/` 아래 `00. MarkDown/`)는 자동으로 내려가 스캔하여 각각 올바른 형식 폴더(`01. PDF/`, `02. Markdown/`)로 배치.
- **형식명(Prefix) 단일 그룹화 (`classifier/prefix.rs`):**
  - `IEEE*` (`std_ieee`), `KEPIC*` 및 `EN[A-Z]` + 숫자 형식(`ENB 1100`, `END-2110`, `ENE_3000` 등 → `std_kepic`), 기타 표준(`IEC`, `ISO`, `ANSI`, `ASME`, `ASTM`, `NFPA`, `NEMA`, `NUREG`, `EPRI`, `KEPCO`, `KHNP`, `RFC`, `KS` 등) 및 2개 이상 반복되는 일반 대문자 코드 접두사(`SOP-101`/`SOP-102` 등)를 높은 신뢰도(`0.90`, `High`)로 통합.
- **오프라인 분류 품질 고도화:**
  - 내장 Seed Taxonomy를 **23개 목적 기반 주제**(`careers_resumes`, `admin_certificates`, `hr_work_admin`, `personal_health`, `travel_lifestyle`, `real_estate_housing`, `presentations_pitch`, `product_project`, `sales_marketing`, `software_installers`, `archives_backups` 등)로 확장.
  - **한글 복합명사 부분 매칭**(띄어쓰기 없는 `삼성전자입사지원서.pdf`, `카카오자기소개서.docx`, `월세임대차계약서.pdf`, `2026건강검진결과표.pdf` 등) 및 영문 단·복수 정규화 지원.
  - 직속 부모뿐 아니라 모든 비-범용 상위 폴더 경로 토큰 반영, 한글 2-gram 가중치 조정(`0.35 → 0.15`), 클러스터 라벨 노이즈 단어 제거, 기본 유사도 임계값 조정(`0.38`).

## 21.4 Preview Manual Editing

- **예정 주제 폴더 이름 변경:** 각 주제 폴더의 인라인 이름 변경(`Pencil`) 지원(중첩 `01. PDF/IEEE` 경로 접두사 유지, 변경 시 `CREATE_DIR`·대상 경로·`planHash` 즉시 재계산).
- **수동 폴더 추가:** 빈 사용자 폴더 추가·삭제 지원.
- **파일/폴더 이동 대상 수동 변경:** 작업 목록의 **이동 대상 폴더** 드롭다운으로 항목별 목적지 즉시 변경(`수동` 배지 표시). 사용자가 수동 지정한 폴더/항목은 1개만 있어도 최소 2개 규칙 강등 대상에서 제외.

## 21.5 Custom Rules Markdown (`.md`) & PARA-JD (`pilot_rules.md`)

- **UI 선택 및 저장:** 설정 화면(`규칙 .md 선택` / `예시 .md 저장` / `기본값 복원`) 및 대시보드 규칙 배지에서 `.md` 파일 선택 가능, 경로는 SQLite(`rules.md_path`)에 저장(100 KiB 이하 UTF-8 가드).
- **이중 포맷 지원 (`classifier/rules_md.rs`, 순수 Rust 무의존 파서):**
  1. **간편 Markdown 규칙:** `## 기본 정책` (`group_by_format`, `min_group_size`), `## 형식명 접두사`, `## 주제 키워드`, `## 확장자 형식 폴더`.
  2. **`pilot_rules.md` (`PARA-JD-Hybrid-Adaptive`) 전체 명세:**
     - YAML Frontmatter (`algorithm_name`, `max_folder_depth`, `ai_policy.confidence_threshold`, `ai_policy.fallback_folder`, `safety_policy.never_touch_patterns`, `naming_convention.strip_redundant_suffixes`).
     - `[MACHINE_READABLE_TAXONOMY]`: 고정 디렉터리 트리 및 `#` 주석 한국어 키워드 자동 추출.
     - `[MACHINE_READABLE_RULES]`: Stage 2 고속 규칙(`extensions`, `filename_regex` with `(?i)`/`|`/`\s?`, `rename_template`, `{mtime.year}`/`{mtime.month}`/`{exif.year}`/`{exif.month}`/`{exif.day}`/`{exif.time}`/`{orig_name}` 치환).
- **직접 경로 라우팅 및 안전 패턴:** `direct_taxonomy_mode` 활성화 시 고정 경로(`20_Areas/21_Finance_Tax/...`, `00_Inbox/00.01_Needs_Review` 등)로 직접 배치하며, `never_touch_patterns`는 스캔 제외 패턴에 자동 병합.
- **AI 프롬프트 연동:** 선택된 `.md` 파일 전문(최대 10,000자)을 Gemini AI 프롬프트에 전달해 자유로운 규칙 설명도 반영.

## 21.6 Pure-Rust EXIF & Media Capture-Date Extractor (`R02_Personal_Photos_EXIF`)

- **구현 모듈:** `crates/folderpilot-core/src/extractor/exif.rs` (외부 크레이트 추가 없음, 선두 2 MiB 상한 및 엄격한 경계 검사).
- **지원 포맷:**
  - **JPEG (`.jpg`, `.jpeg`):** APP1 `Exif\0\0` TIFF IFD0 → `ExifIFD` (`DateTimeOriginal` `0x9003` → `DateTimeDigitized` `0x9004` → `DateTime` `0x0132`), LE/BE 지원.
  - **TIFF / DNG / RAW (`.tif`, `.tiff`, `.dng`, `.raw`):** TIFF 헤더 직접 파싱.
  - **HEIC / HEIF (`.heic`, `.heif`):** 내장 `Exif\0\0` TIFF 스캔 + ISO BMFF 폴백.
  - **MP4 / MOV (`.mp4`, `.mov`):** ISO BMFF `moov` → `mvhd` 생성 시각 파싱.
- **`R02` 동작:** EXIF 촬영일이 유효하게 검출된 경우에만 `20_Areas/24_Media_Personal/{exif.year}/{exif.month}/{exif.year}-{exif.month}-{exif.day}_{exif.time}_{orig_name}` 경로로 라우팅·파일명 제안을 적용하며, EXIF가 없는 사진은 허위 날짜를 만들지 않고 다음 단계(`00_Inbox/00.01_Needs_Review` 등)로 전달.

## 21.7 Verification Status & Release Artifacts (2026-12-20)

- **프론트엔드:** `pnpm lint` (`--max-warnings 0`), `pnpm typecheck`, `pnpm build` 통과.
- **Rust 정적 검사:** `cargo fmt --all`, `cargo clippy --workspace --all-targets --all-features -- -D warnings` 경고 0건 통과.
- **테스트:** `cargo test --workspace` **59/59 통과** (`live_gemini_smoke_test` 1건 `ignored`, 별도 실행 시 `.env` 키로 32.84초 통과 확인).
- **코어 모듈 격리:** `folderpilot-core`에 네트워크/TLS/Tauri/`dotenvy` 의존성 없음 유지.
- **빌드 산출물:**
  - 실행 파일: `target/release/folderpilot.exe`
  - 설치 프로그램: `target/release/bundle/nsis/FolderPilot_0.1.0_x64-setup.exe` (**4.89 MiB**)

## 21.8 Remaining Manual Checks & Out-of-Scope Items

- 실제 사용자 폴더(`D:\BackUp\2.Company\ITCS` 등) 및 스마트폰 촬영본(`.jpg`, `.heic`, `.mp4`, `.mov`) 대상 GUI 시나리오 수동 검증.
- 파일 끝(`tail`)에 `moov` 박스가 위치한 대용량 `.mp4`/`.mov` 영상의 EXIF/생성일 스캔은 선두 2 MiB 범위 외일 경우 미검출로 안전 처리됨.
- WebView2 미설치·오프라인 클린 PC 환경 설치 및 재부팅 복구 수동 테스트.
- `pilot_rules.md` Stage 4 정기 스케줄 노화/격리소 자동 정리(30일/90일/14일) 및 일반 문서 파일명 자동 변경(`strip_redundant_suffixes` 자동 적용)은 안전을 위해 향후 확장 항목으로 유지.

---

# 22. Updates & Enhancements (2026-12-22)

## 22.1 Executable Binary Naming (`YPFolderPilot.exe`)

- `src-tauri/Cargo.toml`에 `default-run = "YPFolderPilot"` 및 `[[bin]] name = "YPFolderPilot"`을 추가해 최종 릴리즈 실행 파일 이름을 **`target/release/YPFolderPilot.exe`**로 변경했다(크레이트명 `folderpilot` 및 라이브러리명 `folderpilot_lib`은 유지).

## 22.2 Content-Based Taxonomy Year Auto-Binding (`rules/사무용_RULES.md`)

- **배경:** `rules/사무용_RULES.md` 등 `[MACHINE_READABLE_TAXONOMY]`의 하위 폴더에 `"연도별"`을 지정한 경우, 파일명에 키워드가 없는 문서는 내용 기반 분류 결과가 `"10. 회의기록/연도별"`처럼 리터럴로 제안되어 미리보기에서 연도 폴더를 수동 확인해야 하는 한계가 있었다.
- **구현 내용:**
  - `crates/folderpilot-core/src/classifier/rules_md.rs`:
    - `parse_taxonomy_yaml`에서 `subfolders`의 `"연도별"`, `"{연도}"`, `"{year}"`, `"{YYYY}"`, `"YYYY"`를 `"{mtime.year}"` 템플릿으로 정규화(`normalize_taxonomy_subfolder_template`).
    - `interpolate_target_template`을 `pub`으로 공개하고 `classifier/mod.rs`에서 재수출해 고속 규칙과 내용 기반 분류가 동일한 치환 로직을 공유하도록 통합.
  - `crates/folderpilot-core/src/classifier/mod.rs`:
    - `direct_taxonomy_mode`에서 내용 기반 분류 결과(`topic_label`)에 `{...}` 템플릿 플레이스홀더가 포함된 경우 파일 수정일(`modified_at`) 또는 EXIF 촬영일을 이용해 실제 연도 경로(예: `"10. 회의기록/2025"`)로 자동 치환하고 `topic_key`(`direct::...`) 및 `decision_reason`을 함께 갱신.
    - 타임스탬프가 없는 경우 미치환 세그먼트를 제거해 리터럴 `"연도별"` 또는 `"{mtime.year}"` 폴더가 생성되지 않도록 방지.

## 22.3 Rule-Aware Unnumbered Fallback (Duplicate Decimal Fix)

- **배경:** `rules/사무용_RULES.md` 실행 시 Johnny.Decimal 번호가 없는 분류 결과(TF-IDF 클러스터/AI 응답 등)가 `grouping.rs`의 하드코딩된 `UNNUMBERED_FALLBACK_FOLDER`(`"30. Resources/99. Etc"`)로 이동하여, 규칙에 정의된 `"30. 계약_공문/2026"`과 동일 decimal(`30.`) 폴더가 중복 생성되는 문제가 발생했다.
- **구현 내용:**
  - `crates/folderpilot-core/src/models/plan.rs`: `PlanningOptions`에 `unnumbered_fallback_folder: Option<String>` 필드 추가.
  - `crates/folderpilot-core/src/organizer/grouping.rs`: `direct_taxonomy_mode`에서 미번호 항목 폴백 경로를 `options.unnumbered_fallback_folder` → `options.fallback_folder` → `UNNUMBERED_FALLBACK_FOLDER`(`"30. Resources/99. Etc"`) 순으로 결정하도록 수정.
  - `src-tauri/src/commands/analysis.rs`: `plan_opts` 및 `options` 생성 시 규칙의 `unnumbered_fallback_folder`를 플래너에 전달.
  - `src-tauri/src/ai/gemini.rs`: 프롬프트 내 하드코딩된 `30. Resources/99. Etc` 안내를 규칙 파일의 `unnumbered_fallback_folder`/`fallback_folder`를 우선시하도록 수정.

## 22.4 Office Rules `이력서/포트폴리오` Consolidation & Preview Filename Search

- **`rules/사무용_RULES.md`:**
  - `55. 이력서` 주제 폴더(`subfolders: - "연도별"`) 및 최우선 고속 규칙 `O01b_Resume_Portfolio` 추가.
  - 파일명에 `이력서`, `포트폴리오`, `자기소개서`, `자소서`, `경력기술서`, `resume`, `portfolio`가 포함된 모든 파일은 확장자와 무관하게 **`55. 이력서/{mtime.year}`**로 통합 분류.
- **미리보기 파일명/패턴 검색 (`src/pages/PreviewPage.tsx`, `src/i18n/ko.ts`, `src/i18n/en.ts`):**
  - 우측 작업 목록 헤더에 실시간 검색 입력창(`Search` / `X` 초기화 / 일치 건수 배지 / `전체 그룹에서 검색`) 추가.
  - 대소문자 무시 부분 문자열 매칭 및 `*`/`?` 와일드카드 패턴 매칭으로 대상 파일명(`sourceRelPath`·`targetRelPath`의 파일명)을 필터링하여 **기존 위치 → 이동 예정 위치**를 즉시 확인 가능.

## 22.5 Pure-Rust Internalized Topic Modeling (LDA + NTM Ensemble)

- **배경:** 특정 규칙(`이력서/포트폴리오` 등)에만 의존하지 않고, 사전 정의 키워드/규칙으로 잡히지 않는 문서들도 잠재 주제를 자동 발견하여 묶을 수 있도록 **LDA**와 **NTM** 알고리즘을 외부 ML 크레이트 없이 순수 Rust로 내재화하고 기본값으로 활성화했다.
- **구현 모듈 (`crates/folderpilot-core/src/classifier/topic_model.rs`):**
  - **LDA (Latent Dirichlet Allocation):** Collapsed Gibbs Sampling(35회 반복, 고정 시드 `SplitMix64`)으로 문서-토픽(`theta`)·토픽-단어(`phi`) 분포를 결정론적으로 추정.
  - **NTM (Neural Topic Model):** 경량 ProdLDA 스타일 Bag-of-Words softmax 오토인코더(해석적 역전파, `tanh` 은닉층, L2 정규화) 학습.
  - **앙상블 정렬 및 결합:** LDA/NTM 토픽-단어 분포의 코사인 유사도 기반 그리디 정렬 후 `0.5 * theta_lda + 0.5 * theta_ntm`으로 융합, 사후 확률 `>= 0.45` 및 최소 문서 수 `>= 2` 조건 충족 시 잠재 주제(`topic_model_<slug>`) 생성.
- **기본값 통합 (`crates/folderpilot-core/src/classifier/mod.rs`):**
  - `ClassificationConfig::use_topic_modeling = true`를 기본값으로 설정.
  - Stage 2b에서 미분류·미클러스터링 문서에 대해 `discover_topics_lda_ntm`을 자동 실행하며, `direct_taxonomy_mode`에서는 발견된 토픽 키워드와 일치하는 Johnny.Decimal 폴더가 있으면 정렬·연도 치환하고 그렇지 않으면 규칙의 `unnumbered_fallback_folder`를 안전하게 유지.

## 22.6 Build-Time `os error 32` Lock-Safe Packaging

- **원인 및 대응:** 실행 파일이 닫혀 있어도 Windows Defender 실시간 검사·검색 인덱서·탐색기 미리보기가 링크 직후 `YPFolderPilot.exe`를 잠시 잠가 Tauri 번들 패치 단계에서 `os error 32`가 발생할 수 있다.
- **구현 (`scripts/build-windows.ps1`, `package.json` `build:win`):**
  - 실행 중인 `YPFolderPilot` 프로세스를 사전 감지하고, `pnpm tauri build --no-bundle` 완료 후 배타적 파일 오픈 확인으로 잠금 해제를 대기한 뒤 `pnpm tauri bundle --bundles nsis`를 최대 3회 재시도.
  - 런타임 파일 이동/삭제는 기존 `folderpilot-core`의 `ERROR_SHARING_VIOLATION (32)` / `ERROR_LOCK_VIOLATION (33)` → `CoreError::FileLocked` 백오프 재시도를 그대로 유지.

## 22.7 Default 3-Level Hierarchy (`주제별 → 서브 주제별 → 연도별`)

- **배경:** 기본 내장 모드에서 파일 포맷(`01. PDF/`, `02. Markdown/`)을 최상위 폴더로 두는 대신 **`주제별 → 서브 주제별 → 연도별`** 3단계 폴더 계층을 기본으로 사용하도록 고도화했다.
- **구현 내용:**
  - `crates/folderpilot-core/src/models/plan.rs`: `PlanningOptions`에 `topic_subtopic_year_mode: bool` 추가.
  - `crates/folderpilot-core/src/organizer/grouping.rs`:
    - `use_tsy` 활성화 시 표준 규격(`std_*`)은 `기술 및 규격/<규격명>/<YYYY>`, 코드 접두사(`prefix_*`/`custom_prefix_*`)는 `문서 코드/<접두사>/<YYYY>`, 일반·LDA+NTM·클러스터 주제는 `<NN>. <주제>/<최우선 보조 키워드 또는 일반>/<YYYY>`로 배치.
    - `min_group_size` 및 `singleton_keys` 판정을 상위 주제(`tsy_parent_key`) 단위로 수행하여 같은 주제의 파일들이 서브 주제/연도가 달라도 함께 묶이고 단독 주제만 `00. Resources/`로 이동하도록 보장.
  - `src-tauri/src/commands/analysis.rs`: 기본 `group_by_format`을 `false`로 전환하고 `!direct_taxonomy_mode && !group_by_format`일 때 `topic_subtopic_year_mode: true`를 기본 활성화. (`.md` 규칙에 `group_by_format: true` 명시 시 기존 형식별 모드 호환 유지.)

## 22.8 Max Top-Level Topic Limit (`max_top_level_topics`)

- **기능 요약:** 분류 시 생성되는 최상위 주제 폴더 수를 제한할 수 있도록 코어 엔진·`rules_md` 파서·SQLite 저장소·Tauri IPC·설정 UI 전반을 확장했다(`None` = 제한 없음, `Some(N)` = 파일 수가 많은 상위 `N`개 유지).
- **구현 내용:**
  - `crates/folderpilot-core/src/config.rs` / `storage/repository.rs`: `AppSettings::max_top_level_topics: Option<usize>` 추가(0 이하 검증 차단, SQLite 키 `organizer.max_top_level_topics`).
  - `crates/folderpilot-core/src/models/plan.rs` / `organizer/grouping.rs`: `PlanningOptions::max_top_level_topics` 추가. `topic_subtopic_year_mode`, `direct_taxonomy_mode`, `group_by_format`, 레거시 플랫 모드 모두에서 상위 주제 개수를 항목 수 내림차순으로 절삭하고 초과 자동 분류 항목은 `TOPIC_LIMIT_EXCEEDED` 경고와 함께 폴백 폴더(`00. Resources` 또는 규칙 `fallback_folder`)로 이동(수동 오버라이드 항목은 보호).
  - `crates/folderpilot-core/src/classifier/rules_md.rs`: `## 기본 정책`(`max_top_level_topics` / `max_topics` / `최대주제수` / `최대_주제수`) 및 YAML Frontmatter 파싱 지원.
  - `src-tauri/src/commands/analysis.rs`: 규칙 파일의 `max_top_level_topics`를 우선 적용하고 없으면 앱 설정값을 사용.
  - `src/pages/SettingsPage.tsx` / `src/types/ipc.ts` / `src/i18n/ko.ts`·`en.ts` / `src/App.tsx`: `최상위 분류 주제 수 제한` 입력 필드 및 유효성 검사(1 이상 정수 또는 빈칸=제한 없음) 추가.

## 22.9 Sequential Gap-Fill Numbering & Extension Subtopic Filter

- **원인:** 루트 폴더에 기존 `98. ...`처럼 높은 숫자로 시작하는 폴더가 있으면 `validate_root()`가 이를 `existing_managed_folders`로 인식하여 `max_existing_num + 1 = 99`부터 번호를 부여하고, `estimated_max >= 100`이 되어 3자리(`099`, `100`, `101`...)로 뛰는 현상이 발생했다.
- **구현 (`crates/folderpilot-core/src/organizer/grouping.rs`):**
  - `used_nums` 집합으로 기존 사용 번호만 건너뛰고 `1`부터 빈 번호를 순차 부여하는 `next_available_num` 및 `estimate_max_assigned_num`을 도입(`group_by_format`, `topic_subtopic_year_mode`, 레거시 플랫 모드 모두 적용).
  - `derive_topic_and_subtopic`에 `is_extension_like_term` 필터를 추가해 `.png`, `png`, `.pdf`, `docx` 등 파일 확장자 키워드가 서브 주제 폴더명으로 선택되지 않고 의미 있는 보조 키워드 또는 `일반`으로 폴백하도록 개선.

## 22.10 Existing Similar Structure Preservation (Option C — Hybrid)

- **배경:** 기본 내장 규칙(`주제별 → 서브 주제별 → 연도별`)과 유사한 기존 폴더 구조가 있을 때, 하위 폴더의 자료들이 서로 다른 주제로 흩어지지 않고 같은 폴더 아래에 유지·정렬되도록 **방안 C(혼합)**를 적용했다.
- **구현 내용:**
  - `crates/folderpilot-core/src/scanner/unit_detector.rs`: `is_year_folder_name` (`1900..=2100` 4자리 연도) 및 `has_year_organized_structure` (`<Topic>/<YYYY>` 또는 `<Topic>/<SubTopic>/<YYYY>` 감지, 범용 덤프 폴더 제외) 추가.
  - `crates/folderpilot-core/src/scanner/directory.rs`: `SmartUnit` 모드에서 `has_year_organized_structure`가 참인 폴더를 `subtree_has_mixed_prefix_files`보다 먼저 **`AtomicFolder`**로 보존(방안 A).
  - `crates/folderpilot-core/src/organizer/grouping.rs`: `topic_subtopic_year_mode`에서 범용 덤프 폴더가 아닌 `<상위주제>/<서브주제>/파일` 구조의 파일은 **`derive_inherited_folder_topic`**을 통해 `<상위주제>`(선두 번호 제거)와 `<서브주제>`를 공통 상속하고 연도(`YYYY`)만 정렬(방안 B).

## 22.11 Stage 0.5 Corpus-Wide Filename Keyword Consolidation

- **배경:** `영업팀_업무리스트_회의록.docx`, `보안점검_업무리스트_보고서.pdf`, `개발팀_업무리스트_v1.xlsx`, `주간업무리스트.xlsx`처럼 동일한 핵심 키워드(`업무리스트`)를 공유하는 파일들이 개별 Taxonomy 단어(`회의록`, `보고서`, `보안점검`)에 먼저 걸려 서로 다른 최상위 폴더로 흩어지는 문제를 해결했다.
- **구현 (`crates/folderpilot-core/src/classifier/mod.rs`):**
  - `compute_keyword_groups`: 코퍼스 전체 파일명에서 한글 3자 이상 / 영문 4자 이상(불용어·확장자·숫자·버전 제외)의 반복 키워드(`DF >= 2`)를 탐색하고, 복합명사 부분 문자열 일치(`주간업무리스트` → `업무리스트`)까지 반영.
  - 특이도 가중치 점수(`DF * min(len, 8) * hangul_boost`)가 가장 높은 대표 키워드를 최상위 주제(`kwgroup::<slug>`)로 고정해 동일 폴더 아래로 통합하고, 나머지 최우선 보조 파일명 토큰을 `filename_subkeyword`로 전달해 Level 2 서브 폴더 + Level 3 연도(`YYYY`)로 자동 분류.
  - `.md` 고속 규칙, 표준 규격 접두사(`IEEE`/`KEPIC`/`ISO` 등), Option C 보존 폴더는 기존 우선순위를 그대로 유지.

## 22.12 Verification & Release Artifacts (2026-12-22)

- **검증 통과:**
  - `cargo test -p folderpilot-core --test classifier_golden -- consolidates_recurring_korean_filename_keyword_with_subfolders` 통과.
  - `cargo test -p folderpilot-core --test planning_invariants` **9/9 통과**.
- **빌드 산출물 (`pnpm build:win`):**
  - 실행 파일: `target/release/YPFolderPilot.exe` (**19,301,376 bytes**)
  - 설치 프로그램: `target/release/bundle/nsis/FolderPilot_0.1.0_x64-setup.exe` (**5,196,422 bytes**)

---

# 23. Final Classification Algorithm Summary (2026-12-22)

본 절은 2026-12-22 기준 최종 확정·빌드된 **YPFolderPilot**의 전체 분류 및 폴더 배치 알고리즘을 단일 기준으로 요약한다.

## 23.1 End-to-End Pipeline

1. **기존 구조 판별 (`scanner/unit_detector.rs`, `scanner/directory.rs` — Option C):**
   - 프로젝트 마커 폴더 및 이미 `<주제>/<YYYY>` 또는 `<주제>/<서브주제>/<YYYY>` 구조를 갖춘 폴더는 `AtomicFolder`로 보존(`has_year_organized_structure`).
   - 범용 덤프 폴더(`Downloads`, `새 폴더`, `00. Resources` 등)가 아닌 `<상위주제>/<서브주제>/파일` 구조의 파일은 `grouping.rs::derive_inherited_folder_topic`을 통해 상위 주제·서브 주제를 공통 상속하고 연도(`YYYY`)만 정렬.
2. **사용자 `.md` 고속 규칙 (`classifier/rules_md.rs` — 선택 시 최우선):**
   - `[MACHINE_READABLE_RULES]`를 순차 검사해 첫 일치 항목을 즉시 라우팅하며 `{mtime.year}`, `{mtime.month}`, `{exif.year}`, `{exif.month}`, `{exif.day}`, `{exif.time}`, `{orig_name}` 템플릿 치환.
3. **Stage 0 — 표준 규격 / 코드 접두사 통합 (`classifier/prefix.rs`):**
   - `IEEE`, `KEPIC`(`ENB`/`END`/`ENE`/`EME`/`QAP`), `IEC`, `ISO` 등 표준 규격 및 반복 대문자 코드 접두사 통합.
4. **Stage 0.5 — 코퍼스 파일명 핵심 키워드 통합 (`classifier/mod.rs::compute_keyword_groups`):**
   - 기본 내장 모드(`!direct_taxonomy_mode`)에서 전체 파일명의 반복 키워드(`DF >= 2`, 한글 3자 이상 / 영문 4자 이상, 불용어·확장자·숫자·버전 제외)와 복합명사 부분 문자열 일치(`주간업무리스트` → `업무리스트`) 탐지.
   - 점수(`DF * min(len, 8) * hangul_boost`)가 가장 높은 대표 키워드로 최상위 주제를 단일화(`kwgroup::<slug>`)하고, 나머지 최우선 보조 키워드를 `filename_subkeyword`로 넘겨 Level 2 서브 폴더로 분리.
5. **Stage 1 — Taxonomy 매칭 (`classifier/taxonomy.rs`, `classifier/rules_md.rs`):**
   - 23개 내장 Seed Taxonomy 또는 사용자 `[MACHINE_READABLE_TAXONOMY]`를 파일명(3.0)·제목(2.5)·상위 폴더(1.5)·본문(1.0) 가중치로 매칭.
   - 하위 폴더의 `연도별`, `{연도}`, `{year}`, `{YYYY}`, `YYYY`는 `{mtime.year}`로 정규화되며, 내용 기반 분류 결과에도 `interpolate_target_template`을 적용해 실제 연도 폴더로 결합.
6. **Stage 2a — TF-IDF 코사인 유사도 & Same-Stem 클러스터링 (`classifier/tfidf.rs`, `classifier/similarity.rs`):**
   - 미분류 항목의 동일 파일명 줄기(same-stem) 및 코사인 유사도 기반 클러스터링.
7. **Stage 2b — 순수 Rust 내장 LDA + NTM 앙상블 토픽 모델링 (`classifier/topic_model.rs`):**
   - `ClassificationConfig::use_topic_modeling = true`(기본 ON)로 남은 미분류 문서에 대해 **LDA(Collapsed Gibbs Sampling, 35회)** + **NTM(ProdLDA 스타일 softmax 오토인코더, 25 epoch)**을 고정 시드 `SplitMix64`로 결정론적 실행.
   - 코사인 유사도로 토픽을 정렬한 뒤 `0.5 * theta_lda + 0.5 * theta_ntm`으로 융합(`>= 0.45`, 문서 `>= 2`). `direct_taxonomy_mode`에서는 선언된 decimal 폴더에 정렬하고 미매칭 시 `unnumbered_fallback_folder` 유지.
8. **최종 폴더 배치 & 안전 가드 (`organizer/grouping.rs`):**
   - **기본 3단계 계층 (`topic_subtopic_year_mode`):** `<NN>. <주제>/<서브 주제>/<YYYY>/` (확장자 형태 서브 주제 제외, `min_group_size` 상위 주제 단위 판정).
   - **빈 번호 순차 채우기(Gap-fill):** `used_nums`로 사용 중인 번호만 건너뛰고 `01.`, `02.`, ... 순으로 2자리 번호 유지.
   - **최상위 주제 수 제한 (`max_top_level_topics`):** 기본 내장 모드 및 사용자 규칙 모드 모두에서 파일 수 내림차순 상위 `N`개 주제만 유지, 초과 자동 분류 항목은 `TOPIC_LIMIT_EXCEEDED` 경고와 함께 폴백 폴더로 이동(수동 오버라이드 보호).
   - **규칙별 미번호 폴백:** `direct_taxonomy_mode`에서 미번호 항목은 `unnumbered_fallback_folder` → `fallback_folder` → `30. Resources/99. Etc` 순으로 이동하여 중복 decimal 충돌 방지.
   - **선택적 Gemini AI 보조 분류:** `.env`에 유효한 `GEMINI_API_KEY`가 있고 사용자가 동의한 경우에만 불확실 항목의 파일명과 상위 키워드(최대 10개) 전송.