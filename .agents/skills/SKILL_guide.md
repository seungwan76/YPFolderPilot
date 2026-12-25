# Git Skills Guide & AI Reproduction Blueprint

이 문서는 `.agents/skills/` 아래의 모든 Git 스킬(7종)의 **사용법·실전 예시**와, 다른 프로젝트에서 이 문서(`SKILL_guide.md`)를 **AI에게 그대로 전달했을 때 동일한 스킬 세트를 자동 생성·적용할 수 있는 재현 명세서(템플릿 포함)**를 제공합니다.

---

## 1. 전체 스킬 요약

| 스킬 | 경로 | 성격 | 네트워크 | 핵심 용도 | 대표 호출 예시 |
| --- | --- | --- | --- | --- | --- |
| `git-status` | `.agents/skills/git-status/SKILL.md` | 읽기 전용 | 선택(원격 비교) | 저장소·브랜치·upstream·원격 전체 브랜치·보안/대용량 위험 점검 | `git-status`, `/git-status`, `현재 git 상태 확인해줘` |
| `git-pull` | `.agents/skills/git-pull/SKILL.md` | 로컬 갱신 | 필요 | 현재 브랜치 기준으로 원격 최신 커밋을 안전하게 `--ff-only` pull | `git-pull`, `/git-pull`, `최신 코드 받아와줘` |
| `git-push` | `.agents/skills/git-push/SKILL.md` | 로컬+원격 변경 | 필요 | 변경 점검 후 스테이징·커밋·현재 브랜치 push | `git-push`, `/git-push`, `변경사항 커밋하고 푸시해줘` |
| `git-branch-sync` | `.agents/skills/git-branch-sync/SKILL.md` | 다중 원격 변경 | 필요 | 특정 커밋 또는 공통 파일(`.agents/skills/` 등)을 여러/모든 브랜치에 반영 | `git-branch-sync`, `방금 커밋을 모든 브랜치에 반영해줘` |
| `git-merge` | `.agents/skills/git-merge/SKILL.md` | 병합/승격 | 필요 | `feature/* → develop → main` 등 브랜치 병합(테스트·충돌 방지 포함) | `git-merge`, `feature/rust를 develop에 병합해줘` |
| `git-undo` | `.agents/skills/git-undo/SKILL.md` | 복구 | 선택(푸시 여부 확인) | 언스테이징, 파일 복원, 미푸시 커밋 취소(`--soft`), 푸시된 커밋 `revert` | `git-undo`, `방금 커밋 되돌려줘` |
| `git-branch` | `.agents/skills/git-branch/SKILL.md` | 브랜치 관리 | 선택(원격 목록/추적) | 브랜치 목록 조회·생성·전환·정리(단일 브랜치 fetch 설정 대응) | `git-branch`, `feature/export 브랜치 만들어줘` |

> **공통 설계 원칙**
> 1. **저장소 위치 자동 확인**: `git rev-parse --show-toplevel`로 확인하며, 워크스페이스 루트에 `.git`이 없으면 하위 프로젝트 폴더(예: `YPFolderPilot/`)를 확인해 그 안에서 실행합니다.
> 2. **현재 브랜치 동적 감지**: `main` 등을 하드코딩하지 않고 `git branch --show-current` 결과를 `<branch>`로 사용합니다. (Detached `HEAD`이면 중단 후 확인)
> 3. **비파괴 기본값**: `git reset --hard`, `git clean -fd`, `git push --force`는 사용자의 명시적 요청 없이 절대 실행하지 않습니다.
> 4. **원격·upstream 검증**: `origin` URL이 대상 저장소와 일치하는지, upstream이 `origin/<branch>`와 일치하는지 확인합니다.
> 5. **간결한 한국어 보고**: 실행 결과, 대상 브랜치, 커밋 해시, 변경 파일 수, 다음 권장 동작을 요약합니다.

---

## 2. 스킬별 상세 사용법 및 예시

### 2.1 `git-status` (읽기 전용 상태·안전 점검)
아무것도 수정하지 않고 현재 상태와 위험 요소만 점검할 때 사용합니다.

**사용 예**
- `git-status`
- `현재 브랜치가 원격이랑 맞는지 확인해줘`
- `커밋하기 전에 위험한 파일이나 대용량 파일 있는지 git-check 해줘`

**동작 및 확인 항목**
- Git 루트 경로, 원격 URL, 현재 브랜치, upstream 추적 여부, `remote.origin.fetch` 범위(단일 브랜치 추적 여부)
- staged / unstaged / untracked 파일 요약
- 원격 전체 브랜치 해시(`git ls-remote --heads origin`)와 현재 브랜치 동기화 상태
- 민감/임시/대용량 파일(.env, .env.local, node_modules/, dist/, target/, src-tauri/target/, *.log, .tauri/, *.db, *.db-wal, *.db-shm, *.exe, *.msi, .vscode/, .idea/ (keeping .env.example tracked), hardcoded Google API keys (AIza[0-9A-Za-z_-]{20,}) or real GEMINI_API_KEY= values, 100 MB 초과) 탐지

---

### 2.2 `git-pull` (현재 브랜치 최신화)
원격 `origin/<현재브랜치>`의 최신 커밋을 안전하게 받아옵니다.

**사용 예**
- `git-pull`
- `/git-pull`
- `원격 최신 변경사항 받아와줘`

**안전 동작**
- 로컬에 충돌 가능한 미커밋 변경이 있으면 덮어쓰지 않고 stash/commit/abort 중 선택을 요청합니다.
- `git pull --ff-only origin <branch>`를 사용해 분기(divergence) 시 임의 병합하지 않고 그래프를 보여준 뒤 해결 방식을 묻습니다.
- 빌드 영향 파일(src/, crates/, or src-tauri/)이 바뀐 경우 `npm run build` or `npm run build:win` can be run to refresh the Windows build. 안내를 표시합니다.

---

### 2.3 `git-push` (스테이징 · 커밋 · 현재 브랜치 push)
작업 완료 후 변경사항을 안전하게 커밋하고 현재 브랜치로 푸시합니다.

**사용 예**
- `git-push`
- `git-push "Fix save dialog path handling"`
- `작업한 내용 정리해서 원격에 올려줘`

**안전 동작**
- 임시/비밀/빌드 산출물(`.env`, `node_modules/`, `src-tauri/target/`, `dist/` 등) 스테이징 여부를 점검합니다.
- 변경사항과 미푸시 커밋(`ahead 0`)이 모두 없으면 안내 후 종료합니다.
- 원격에 upstream이 없으면 원격 브랜치 생성 가능 여부를 알린 뒤 `git push -u origin <branch>`를 확인합니다.
- 원격이 더 앞서 있어 push가 거절되면 강제 푸시하지 않고 `git-pull` 우선 실행을 제안합니다.

---

### 2.4 `git-branch-sync` (다중/전체 브랜치에 공통 커밋·파일 반영)
`.agents/skills/`, `.agents/rules/`, 문서 등 공통 변경을 여러 브랜치나 모든 브랜치에 안전하게 전파할 때 사용합니다.

**사용 예**
- `git-branch-sync`
- `방금 푸시한 fc8110a 커밋을 모든 브랜치에 반영해줘`
- `.agents/skills/ 폴더 변경사항을 develop, main 브랜치에도 적용해줘`

**안전 동작**
- Fast-forward가 가능한 브랜치는 `git push origin <commit>:refs/heads/<target>`으로 깔끔하게 반영합니다.
- 이미 코드가 갈라진 브랜치는 현재 작업 트리를 건드리지 않는 **임시 worktree**에서 `cherry-pick`을 시도하고, 충돌 시 즉시 abort 후 임시 worktree/ref를 정리합니다.
- 작업 완료 후 브랜치별 변경 전/후 해시와 방식(`fast-forward` / `cherry-pick` / `already up to date` / `conflict skipped`)을 표로 보고합니다.

---

### 2.5 `git-merge` (브랜치 병합 / 승격)
기능 브랜치의 변경분을 `develop` 또는 `main` 등 대상 브랜치에 안전하게 병합합니다.

**사용 예**
- `git-merge feature/rust -> develop`
- `현재 브랜치를 main에 병합해줘`
- `feature/html의 최신 커밋을 develop으로 fast-forward 병합해줘`

**안전 동작**
- 대상 브랜치가 `main`이면 반영 커밋/파일 요약과 병합 방식(`fast-forward` vs `--no-ff`)에 대한 명시적 확인을 받습니다.
- 핵심 코드(src/, crates/, or src-tauri/)가 변경되었거나 `main` 병합 시 `npm run typecheck && npm run lint (and `cargo test` when `crates/` or `src-tauri/` changed)`를 사전 실행해 실패하면 중단합니다.
- 단일 브랜치 `remote.origin.fetch` 환경에서도 명시적 임시 ref로 안전하게 diff/merge를 수행하고, 완료 후 임시 ref/worktree를 정리합니다.
- 충돌 시 `git merge --abort` 후 충돌 파일 목록을 보고합니다.

---

### 2.6 `git-undo` (안전한 되돌리기)
스테이징 실수, 파일 편집 실수, 미푸시 커밋, 이미 푸시된 커밋을 상황에 맞게 데이터 손실 없이 되돌립니다.

**사용 예**
- `git-undo`
- `방금 git add 한 것만 취소해줘` (Case A: `git restore --staged`)
- `gantt.html 수정사항 원래대로 돌려줘` (Case B: diff 확인 후 `git restore -- <path>`)
- `방금 커밋 취소하고 변경사항은 남겨줘` (Case C: 미푸시 커밋 `git reset --soft HEAD~1`)
- `아까 푸시한 abc1234 커밋 취소해줘` (Case D: 푸시된 커밋 `git revert --no-edit abc1234`)

**안전 동작**
- 대상 커밋이 원격에 이미 올라갔는지 먼저 확인합니다.
- 이미 푸시된 커밋은 절대 `reset` + `--force`로 지우지 않고 `git revert`를 사용합니다.

---

### 2.7 `git-branch` (브랜치 목록 · 생성 · 전환 · 정리)
브랜치 생성/전환/삭제를 수행하며, 단일 브랜치 `remote.origin.fetch` 설정을 안전하게 다룹니다.

**사용 예**
- `git-branch` (로컬/원격 전체 브랜치 및 추적 상태 조회)
- `git-branch create feature/pdf-export`
- `git-branch switch develop`
- `병합 끝난 feature/old-ui 브랜치 정리해줘`

**안전 동작**
- 전환 시 미커밋 변경사항이 있으면 stash / commit / abort 중 선택을 요청합니다.
- 단일 브랜치만 추적 중인 경우 `remote.origin.fetch`를 임의로 전체 확장하지 않고 먼저 확인하거나 해당 브랜치 refspec만 추가합니다.
- `main`, `develop`, 현재 브랜치 삭제 및 원격 브랜치 삭제는 명시적 확인 없이 수행하지 않습니다. 미병합 강제 삭제(`-D`)도 기본 금지합니다.

---

## 3. 자주 쓰는 워크플로우 조합

1. **작업 시작**: `git-status` → `git-pull`
2. **일반 기능 작업 마무리**: `git-status` → `git-push`
3. **스킬/규칙/문서 공통 수정 전파**: `git-push` → `git-branch-sync` (모든 브랜치)
4. **기능 브랜치 → 메인 승격**: `git-status` → `git-merge` (`feature/* → develop → main`)
5. **실수 복구**: `git-status` → `git-undo` → (필요 시) `git-push`

---

## 4. AI 재현 / 다른 프로젝트 적용 가이드 (Blueprint)

> **AI에게 지시하는 방법 (복사해서 사용)**
>
> ```text
> 첨부한 SKILL_guide.md의 "4. AI 재현 / 다른 프로젝트 적용 가이드"를 따라서
> 현재 프로젝트에 동일한 7개 Git 스킬과 SKILL_guide.md를 .agents/skills/ 아래에 생성·적용해줘.
> ```

### 4.1 AI 실행 절차 (필수)

이 문서를 전달받은 AI는 다음 순서대로 작업합니다.

1. **대상 프로젝트 자동 조사 (읽기 전용)**
   ```powershell
   git rev-parse --show-toplevel
   git branch --show-current
   git remote get-url origin
   git config --local --get-all remote.origin.fetch
   git config user.name
   git config user.email
   git ls-remote --heads origin
   ```
   추가로 프로젝트 루트(또는 하위 프로젝트 폴더)의 `.gitignore`, `package.json`, `Cargo.toml`, `README.md` 등을 읽어 아래 변수 표를 확정합니다.
   - 만약 프로젝트에 Git 저장소가 없거나 `origin` URL이 없으면 사용자에게 먼저 확인합니다.

2. **프로젝트 변수 확정 표 작성**

   | 플레이스홀더 | 설명 | `YPFolderPilot` 현재 값 |
   | --- | --- | --- |
   | `<PROJECT_NAME>` | 프로젝트 이름 | `YPFolderPilot` |
   | `<PROJECT_SUBDIR>` | 워크스페이스 루트가 Git 루트가 아닐 때 확인할 하위 폴더명 | `YPFolderPilot/` |
   | `<REPO_URL>` | `origin` 원격 저장소 URL | `https://github.com/seungwan76/YPFolderPilot.git` |
   | `<AUTHOR_LABEL>` | 기본 Git author 표기 (`git config user.name` / `user.email`) | `Seungwan Ryu <seungwan76@gmail.com>` |
   | `<SENSITIVE_PATTERNS>` | 커밋 금지 민감/데이터/임시/빌드 경로 패턴 | .env, .env.local, node_modules/, dist/, target/, src-tauri/target/, *.log, .tauri/, *.db, *.db-wal, *.db-shm, *.exe, *.msi, .vscode/, .idea/ (keeping .env.example tracked), hardcoded Google API keys (AIza[0-9A-Za-z_-]{20,}) or real GEMINI_API_KEY= values |
   | `<TEST_COMMAND>` | 병합 전(특히 코드 변경 시) 실행할 테스트 명령 | `npm run typecheck && npm run lint (and `cargo test` when `crates/` or `src-tauri/` changed)` |
   | `<CODE_DIR>` | `<TEST_COMMAND>`를 트리거할 핵심 소스 경로 | `src/, crates/, or src-tauri/` |
   | `<BUILD_HINT_PATHS>` | pull/merge 후 재빌드 안내가 필요한 경로/확장자 | `src/, crates/, or src-tauri/` |
   | `<BUILD_HINT>` | 사용자에게 안내할 빌드 명령/산출물 설명 | `npm run build` or `npm run build:win` can be run to refresh the Windows build. |

3. **스킬 파일 7종 생성**
   아래 `4.2`의 각 템플릿에서 플레이스홀더만 step 2의 실제 값으로 치환하여 다음 경로에 생성합니다.
   - `<PROJECT_ROOT>/.agents/skills/git-pull/SKILL.md`
   - `<PROJECT_ROOT>/.agents/skills/git-push/SKILL.md`
   - `<PROJECT_ROOT>/.agents/skills/git-status/SKILL.md`
   - `<PROJECT_ROOT>/.agents/skills/git-branch-sync/SKILL.md`
   - `<PROJECT_ROOT>/.agents/skills/git-merge/SKILL.md`
   - `<PROJECT_ROOT>/.agents/skills/git-undo/SKILL.md`
   - `<PROJECT_ROOT>/.agents/skills/git-branch/SKILL.md`
   - (선택) 프로젝트에 맞게 변수 표 예시를 갱신한 `<PROJECT_ROOT>/.agents/skills/SKILL_guide.md`

   > **치환 시 주의**
   > - `<TEST_COMMAND>`가 없는 프로젝트라면 `git-merge`의 3단계를 프로젝트에 맞게 생략하거나 수동 검증 단계로 바꿉니다.
   > - `<BUILD_HINT>`가 없는 프로젝트라면 `git-pull` / `git-merge`의 마지막 재빌드 안내 줄을 생략하거나 `npm ci` 등 적절한 안내로 바꿉니다.
   > - `<branch>`, `<source>`, `<target>`, `<source-branch>`, `<commit>`, `<path>`, `<name>`, `<new-branch>`, `<commit message>`, `<tmp-path>`, `<remote-tip>` 등 **런타임 동적 플레이스홀더는 치환하지 말고 그대로 유지**합니다.
   > - 이미 존재하는 프로젝트별 보안 규칙(예: API 키 정규식, `release/` 보호 파일 목록 등)이 있다면 절대 삭제하지 말고 병합해 유지합니다.

4. **생성 결과 검증**
   - 7개 파일 모두 유효한 YAML frontmatter(`name`, `description`)를 가지며 `name`이 폴더명과 일치하는지 확인합니다.
   - `origin main` / `git push origin main` / `git pull --ff-only origin main` 같은 브랜치 하드코딩이 없는지 검색합니다.
   - 프로젝트 변수 플레이스홀더(`<PROJECT_NAME>`, `<REPO_URL>`, `<SENSITIVE_PATTERNS>` 등)가 누락 없이 치환되었는지 확인합니다.
   - 커밋·푸시는 사용자의 승인 후 진행하며, 여러 브랜치가 있으면 `git-branch-sync` 방식으로 전파할지 사용자에게 묻습니다.

---

### 4.2 스킬 생성용 전체 템플릿 (7종)

#### Template 1: `.agents/skills/git-pull/SKILL.md`
````markdown
---
name: git-pull
description: >-
  Pulls the latest changes for the current local branch from
  <REPO_URL> (origin/<current-branch>)
  into the current <PROJECT_NAME> project. Use this skill whenever the user says
  "git-pull", "/git-pull", or asks to pull/sync the latest changes from GitHub for this project.
---

# git-pull (<PROJECT_NAME>)

Pull the latest commits from `<REPO_URL>` (`origin/<current-branch>`) safely into the local workspace.

## Target Repository
- Remote: `origin` (`<REPO_URL>`)
- Branch: Detected dynamically from the current checked-out Git branch (`<branch>`)

## Steps

1. **Locate the Git repository, detect the current branch, and check remote configuration**
   Run inside the workspace (if the workspace root is not a Git repository itself, check whether a project subfolder such as `<PROJECT_SUBDIR>` contains `.git` and run commands there):
   ```powershell
   git rev-parse --show-toplevel
   git branch --show-current
   git status --short --branch
   git remote get-url origin
   ```
   - If no Git repository exists in the current project, stop and inform the user.
   - Save the output of `git branch --show-current` as `<branch>`. If it is empty (detached `HEAD`), stop and ask the user which branch to pull.
   - Verify `origin` points to `<REPO_URL>`. If missing or different, stop and confirm with the user before changing remotes.
   - Optionally check the configured upstream with `git rev-parse --abbrev-ref --symbolic-full-name "@{u}"`; if it differs from `origin/<branch>`, report the mismatch and confirm with the user before pulling.
   - If there are uncommitted local changes that could conflict with incoming commits, report them to the user and ask whether to stash, commit, or abort (do **not** run `git reset --hard` or discard local changes).

2. **Pull latest changes from `origin <branch>`**
   Run (outside the sandbox if network access to `github.com` is blocked by sandbox policy):
   ```powershell
   git pull --ff-only origin <branch>
   ```
   - If `--ff-only` fails because local and remote branches diverged, do **not** force-merge or rebase blindly; show `git log --oneline --graph -n 10 --all` and ask the user how to resolve.

3. **Report result**
   Summarize concisely in Korean:
   - Target repository and actual branch (`<branch>`)
   - Whether the workspace was already up to date or updated
   - New commit hash(es) and changed file list (`git log -n 5 --oneline` or `git diff --stat ORIG_HEAD..HEAD` when updated)
   - If <BUILD_HINT_PATHS> changed, note that <BUILD_HINT>
````

#### Template 2: `.agents/skills/git-push/SKILL.md`
````markdown
---
name: git-push
description: >-
  Stages, commits, and pushes completed changes in the current <PROJECT_NAME> project
  to <REPO_URL> (origin/<current-branch>). Use this
  skill whenever the user says "git-push", "/git-push", or asks to push/apply
  completed work to GitHub for this project.
---

# git-push (<PROJECT_NAME>)

Stage, commit, and push local project changes safely to `<REPO_URL>` (`origin/<current-branch>`).

## Target Repository
- Remote: `origin` (`<REPO_URL>`)
- Branch: Detected dynamically from the current checked-out Git branch (`<branch>`)

## Steps

1. **Locate the Git repository, detect the current branch, and inspect status/diff/remote**
   Run inside the workspace (if the workspace root is not a Git repository itself, check whether a project subfolder such as `<PROJECT_SUBDIR>` contains `.git` and run commands there):
   ```powershell
   git rev-parse --show-toplevel
   git branch --show-current
   git status --short --branch
   git diff --stat
   git remote get-url origin
   ```
   - If no Git repository exists in the current project, stop and inform the user.
   - Save the output of `git branch --show-current` as `<branch>`. If it is empty (detached `HEAD`), stop and ask the user which branch to push to.
   - Verify `origin` points to `<REPO_URL>`. If missing or different, stop and confirm with the user.
   - Optionally check the configured upstream with `git rev-parse --abbrev-ref --symbolic-full-name "@{u}"`; if it differs from `origin/<branch>`, report the mismatch and confirm with the user before pushing.
   - Check that no unintended temporary/build/secret files (<SENSITIVE_PATTERNS>) or files over 100 MB are being staged.
   - If there are no local changes and no unpushed commits (`ahead 0`), inform the user and stop.

2. **Stage and commit changes**
   - If there are uncommitted changes:
     ```powershell
     git add -A
     git status --short
     ```
   - Write a clear, concise commit message summarizing the actual changes (or use the exact message supplied by the user).
   - Commit with:
     ```powershell
     git commit -m "<commit message>"
     ```
   - If the user has not changed Git author config, do not override it; use the configured `<AUTHOR_LABEL>`.

3. **Push to `origin <branch>`**
   Run (outside the sandbox if network access to `github.com` is blocked by sandbox policy):
   ```powershell
   git push origin <branch>
   ```
   - If no upstream tracking branch is configured for `<branch>`, use `git push -u origin <branch>` only after confirming with the user if unintended remote branch creation is possible.
   - Never use `--force` unless explicitly requested by the user.
   - If push is rejected because the remote has newer commits, stop and report it (offer to run `git-pull` first and resolve any conflict before pushing again).

4. **Report result**
   Summarize concisely in Korean:
   - Pushed commit hash and message
   - Number of changed files (`git show --stat --oneline HEAD`)
   - Target repository and actual branch (`<REPO_URL>`, `<branch>`)
````

#### Template 3: `.agents/skills/git-status/SKILL.md`
````markdown
---
name: git-status
description: >-
  Performs a read-only inspection of the current <PROJECT_NAME> Git repository,
  checked-out branch, upstream tracking status, all remote branch heads,
  and potential secret/user-data/large-file risks. Use this skill whenever the
  user says "git-status", "/git-status", "git-check", or asks to inspect the
  current Git state and branch sync status safely.
---

# git-status (<PROJECT_NAME>)

Inspect the local working tree, current branch, upstream alignment, all remote branch positions, and staging safety risks without modifying any files or refs.

## Target Repository
- Remote: `origin` (`<REPO_URL>`)
- Mode: **Read-only** (never runs `add`, `commit`, `push`, `pull`, `reset`, `checkout`, or `stash`)

## Steps

1. **Locate the Git repository and inspect local state**
   Run inside the workspace (if the workspace root is not a Git repository itself, check whether a project subfolder such as `<PROJECT_SUBDIR>` contains `.git` and run commands there):
   ```powershell
   git rev-parse --show-toplevel
   git branch --show-current
   git status --short --branch
   git remote get-url origin
   git config --local --get-all remote.origin.fetch
   ```
   - If no Git repository exists in the current project, stop and inform the user.
   - Save the output of `git branch --show-current` as `<branch>` (if empty, note detached `HEAD`).
   - Check the configured upstream with `git rev-parse --abbrev-ref --symbolic-full-name "@{u}"` (if none exists, report it as unset).
   - Check `git diff --stat` and `git diff --cached --stat` to distinguish unstaged vs staged changes.

2. **Check remote branch positions and ahead/behind counts**
   Run (outside the sandbox if network access to `github.com` is blocked by sandbox policy):
   ```powershell
   git ls-remote --heads origin
   git log -n 5 --oneline --decorate
   ```
   - Compare local `<branch>` commit (`git rev-parse HEAD`) against `refs/heads/<branch>` on `origin` and note if other remote branches point to the same or different commits.
   - Note if `remote.origin.fetch` is restricted to a single branch instead of `+refs/heads/*:refs/remotes/origin/*`.

3. **Safety risk scan (read-only)**
   Check untracked, modified, and staged paths from `git status --short` against high-risk patterns:
   - Sensitive / local runtime / build patterns: <SENSITIVE_PATTERNS>
   - Large files exceeding 100 MB (GitHub limit) using `Get-Item` on changed/untracked files if present
   - If `.agents/skills/` contains pending changes, mention them explicitly.

4. **Report result**
   Summarize concisely in Korean:
   - Git 저장소 루트, 원격 URL 일치 여부, 현재 브랜치(`<branch>`) 및 upstream 상태
   - 작업 트리 상태 (staged / unstaged / untracked 파일 요약)
   - 원격 전체 브랜치 해시 목록 및 현재 브랜치 동기화 상태(최신 / ahead / behind / 분기)
   - 보안·용량·추적 설정(`remote.origin.fetch`) 주의 사항 (없으면 이상 없음 표시)
   - 상황에 맞는 다음 추천 스킬 (예: `git-pull`, `git-push`, `git-branch-sync`, `git-merge`)
````

#### Template 4: `.agents/skills/git-branch-sync/SKILL.md`
````markdown
---
name: git-branch-sync
description: >-
  Propagates a specific commit or shared files (such as .agents/skills/,
  .agents/rules/, or docs) from the current <PROJECT_NAME> branch to selected or
  all remote branches on <REPO_URL> safely via fast-forward or isolated cherry-pick.
  Use this skill whenever the user says "git-branch-sync", "/git-branch-sync", or
  asks to apply a commit or common files across multiple/all branches.
---

# git-branch-sync (<PROJECT_NAME>)

Safely propagate a commit or shared file change from the current branch (`<source-branch>`) to selected target branches (or all remote branches) on `<REPO_URL>` without leaving the user's current working tree in a dirty or switched state.

## Target Repository
- Remote: `origin` (`<REPO_URL>`)
- Source branch: Detected dynamically via `git branch --show-current` (`<source-branch>`)
- Target branches: User-specified list, or all remote branches from `git ls-remote --heads origin` except `<source-branch>`

## Steps

1. **Locate the Git repository, verify source branch, and inspect scope**
   Run inside the workspace (if the workspace root is not a Git repository itself, check whether a project subfolder such as `<PROJECT_SUBDIR>` contains `.git` and run commands there):
   ```powershell
   git rev-parse --show-toplevel
   git branch --show-current
   git status --short --branch
   git remote get-url origin
   git ls-remote --heads origin
   ```
   - If no Git repository exists in the current project, stop and inform the user.
   - Verify `origin` points to `<REPO_URL>`. If missing or different, stop and confirm with the user.
   - Identify what is being propagated (a specific commit hash such as `HEAD`, or specific file paths).
   - If there are uncommitted changes affecting the target files, inform the user and confirm whether to commit them first (e.g., via `git-push`) before syncing.
   - Confirm the target branch list and show each branch's current remote commit hash before making any push.

2. **Choose the safest propagation strategy per target branch**
   For each target branch `<target>` (excluding `<source-branch>`):
   - **Case A — Fast-forward eligible** (remote `<target>` equals `<commit>^` or is an ancestor of `<commit>`, and the entire range `<target>..<commit>` only contains the intended commit(s)):
     ```powershell
     git push origin <commit>:refs/heads/<target>
     ```
     - Never use `--force`.
   - **Case B — Diverged branch** (remote `<target>` has separate commits and cannot fast-forward):
     - Fetch only that branch into a temporary ref without changing `remote.origin.fetch`:
       ```powershell
       git fetch origin refs/heads/<target>:refs/tmp/sync-<target>
       ```
     - Use a temporary `git worktree` (in a temp folder outside the repo, never touching the user's current checkout) to run `git cherry-pick <commit>` (or copy the requested shared files and commit).
     - If any conflict occurs, **abort immediately** (`git cherry-pick --abort`), remove the temporary worktree and temporary ref, report the conflicting files to the user, and stop for that branch.
     - Never force-push or blindly overwrite branch-specific code.
     - If clean, verify `git show --stat HEAD`, push with `git push origin HEAD:refs/heads/<target>`, then remove the temporary worktree and `git update-ref -d refs/tmp/sync-<target>`.

3. **Always clean up temporary worktrees/refs**
   Even if a step fails:
   - `git worktree remove --force <tmp-path>` (only for the temp worktree created in step 2)
   - `git update-ref -d refs/tmp/sync-<target>`
   - Ensure the original checkout remains on `<source-branch>` with its working tree intact.

4. **Verify and report result**
   Run:
   ```powershell
   git ls-remote --heads origin
   git status --short --branch
   ```
   Summarize concisely in Korean:
   - 전파 대상(커밋 해시/메시지 또는 파일 목록)
   - 브랜치별 결과 표 (브랜치명, 변경 전 해시, 변경 후 해시, 방식: `fast-forward` / `cherry-pick` / `already up to date` / `conflict skipped`)
   - 충돌이나 건너뛴 브랜치가 있으면 원인과 수동 해결 방법 안내
   - 로컬 현재 브랜치(`<source-branch>`)가 변경 없이 유지되었음을 명시
````

#### Template 5: `.agents/skills/git-merge/SKILL.md`
````markdown
---
name: git-merge
description: >-
  Safely merges or promotes the current <PROJECT_NAME> branch into a target branch
  (e.g., feature/* -> develop -> main) with diff review, optional test
  verification, conflict guards, and fast-forward or merge-commit confirmation.
  Use this skill whenever the user says "git-merge", "/git-merge",
  "git-promote", or asks to merge one branch into another.
---

# git-merge (<PROJECT_NAME>)

Safely integrate changes from a source branch (`<source>`, defaulting to the current branch) into a target branch (`<target>`, e.g., `develop` or `main`) on `<REPO_URL>`.

## Target Repository
- Remote: `origin` (`<REPO_URL>`)
- Source branch: User-specified or detected via `git branch --show-current` (`<source>`)
- Target branch: Always confirm explicitly with the user if not specified (e.g., `develop` or `main`)

## Steps

1. **Locate the Git repository, verify branches, and protect local work**
   Run inside the workspace (if the workspace root is not a Git repository itself, check whether a project subfolder such as `<PROJECT_SUBDIR>` contains `.git` and run commands there):
   ```powershell
   git rev-parse --show-toplevel
   git branch --show-current
   git status --short --branch
   git remote get-url origin
   git ls-remote --heads origin
   ```
   - If no Git repository exists in the current project, stop and inform the user.
   - Verify `origin` points to `<REPO_URL>`. If missing or different, stop and confirm.
   - If `<source>` is empty (detached `HEAD`), stop and ask the user.
   - If there are uncommitted changes in the working tree, stop and ask whether to commit (`git-push`), stash, or abort before merging.
   - If `<target>` is `main`, require explicit user confirmation of the merge plan (summary of commits/files + merge strategy).

2. **Fetch target & source refs and inspect diff**
   Handle single-branch `remote.origin.fetch` safely by fetching explicit refs:
   ```powershell
   git fetch origin refs/heads/<source>:refs/tmp/merge-<source> refs/heads/<target>:refs/tmp/merge-<target>
   git log --oneline refs/tmp/merge-<target>..refs/tmp/merge-<source>
   git diff --stat refs/tmp/merge-<target>...refs/tmp/merge-<source>
   ```
   - If `<source>` has no new commits ahead of `<target>`, inform the user (`already up to date`), clean up temp refs, and stop.
   - Check whether `git merge-base --is-ancestor refs/tmp/merge-<target> refs/tmp/merge-<source>` succeeds (fast-forward possible) or whether a merge commit is required.
   - Note if `<CODE_DIR>` files changed so tests can be verified.

3. **Run pre-merge verification (when code changed)**
   - If `<CODE_DIR>` files are included in the diff (or when merging into `main`), run:
     ```powershell
     <TEST_COMMAND>
     ```
   - If tests fail, report the failure clearly and stop before merging or pushing.

4. **Perform the merge safely**
   - Ask/confirm the merge strategy if not already specified:
     - **Fast-forward** (preferred when linear): `git push origin refs/tmp/merge-<source>:refs/heads/<target>`
     - **Merge commit (`--no-ff`)**: Use a temporary `git worktree` on `refs/tmp/merge-<target>` so the user's current branch checkout is untouched, run `git merge --no-ff refs/tmp/merge-<source> -m "Merge <source> into <target>"`.
   - If conflicts occur:
     - **Do not** force-resolve blindly.
     - Run `git merge --abort`, list conflicting files, remove temporary worktree/refs, and ask the user how to resolve.
   - Never use `--force` when pushing to `<target>`.
   - After a successful merge, push to `origin <target>` and clean up temporary worktrees/refs (`refs/tmp/merge-*`).

5. **Verify and report result**
   Run:
   ```powershell
   git ls-remote --heads origin
   git status --short --branch
   ```
   Summarize concisely in Korean:
   - 병합 방향 (`<source>` → `<target>`), 병합 방식(`fast-forward` / `--no-ff`)
   - 반영된 커밋 수, 주요 커밋 및 변경 파일 요약
   - 테스트 실행 결과 (실행한 경우)
   - 원격 `<target>` 최신 커밋 해시 및 로컬 작업 브랜치 상태
   - <BUILD_HINT_PATHS> 변경 시 <BUILD_HINT> 안내
````

#### Template 6: `.agents/skills/git-undo/SKILL.md`
````markdown
---
name: git-undo
description: >-
  Safely undoes recent Git actions in <PROJECT_NAME> (unstaging files, reverting
  file edits, soft-resetting an unpushed commit, or creating a revert commit
  for an already-pushed commit) without destructive history rewrites. Use this
  skill whenever the user says "git-undo", "/git-undo", "git-rollback", or
  asks to undo/revert a recent staging, commit, or push safely.
---

# git-undo (<PROJECT_NAME>)

Undo recent staging, local edits, unpushed commits, or pushed commits safely while preventing accidental data loss.

## Target Repository
- Remote: `origin` (`<REPO_URL>`)
- Branch: Detected dynamically via `git branch --show-current` (`<branch>`)
- Safety policy: **Never** run `git reset --hard`, `git clean -fd`, or `git push --force` unless the user explicitly demands it after seeing exactly what will be lost.

## Steps

1. **Locate the Git repository and inspect current state**
   Run inside the workspace (if the workspace root is not a Git repository itself, check whether a project subfolder such as `<PROJECT_SUBDIR>` contains `.git` and run commands there):
   ```powershell
   git rev-parse --show-toplevel
   git branch --show-current
   git status --short --branch
   git log -n 5 --oneline --decorate
   ```
   - If no Git repository exists in the current project, stop and inform the user.
   - Check whether the target commit `<commit>` is already on `origin/<branch>`:
     ```powershell
     git ls-remote --heads origin <branch>
     ```
     and check `git merge-base --is-ancestor <commit> <remote-tip>` (when fetched) or compare hashes directly.

2. **Classify the undo scenario and confirm before modifying anything**
   Show the exact files/commit affected and ask for confirmation when the action modifies commits or discards edits:

   - **Case A — Unstage files (keep local edits)**
     ```powershell
     git restore --staged <path>   # or git restore --staged .
     ```
   - **Case B — Discard uncommitted edits in specific file(s)**
     - Show `git diff -- <path>` first.
     - Only after explicit user confirmation, run:
       ```powershell
       git restore -- <path>
       ```
   - **Case C — Undo latest commit that has NOT been pushed (keep edits staged)**
     ```powershell
     git reset --soft HEAD~1
     ```
     - To keep edits unstaged instead, use `git reset --mixed HEAD~1` (default).
   - **Case D — Undo a commit that has ALREADY been pushed (safe history)**
     - Never rewrite pushed history with `reset` + `--force`.
     - Create a revert commit instead:
       ```powershell
       git revert --no-edit <commit>
       ```
     - If revert conflicts, abort with `git revert --abort` and report the conflicting files.
     - Ask before pushing the revert commit (or use `git-push` workflow).

3. **Verify and report result**
   Run:
   ```powershell
   git status --short --branch
   git log -n 5 --oneline --decorate
   ```
   Summarize concisely in Korean:
   - 실행한 되돌리기 유형 (언스테이징 / 파일 복원 / `reset --soft` / `revert`)
   - 대상 커밋 또는 파일 목록
   - 로컬 변경 내용 보존 여부 및 원격 푸시 필요 여부 (`git-push`)
````

#### Template 7: `.agents/skills/git-branch/SKILL.md`
````markdown
---
name: git-branch
description: >-
  Safely creates, switches, lists, and cleans up branches in <PROJECT_NAME> while
  handling single-branch fetch refspecs and protecting uncommitted local work.
  Use this skill whenever the user says "git-branch", "/git-branch", or asks
  to create, switch, inspect, or delete Git branches.
---

# git-branch (<PROJECT_NAME>)

Manage local and remote branches safely on `<REPO_URL>`, accounting for single-branch `remote.origin.fetch` configurations.

## Target Repository
- Remote: `origin` (`<REPO_URL>`)
- Current branch: Detected dynamically via `git branch --show-current` (`<current>`)

## Steps

1. **Locate the Git repository and inspect branch configuration**
   Run inside the workspace (if the workspace root is not a Git repository itself, check whether a project subfolder such as `<PROJECT_SUBDIR>` contains `.git` and run commands there):
   ```powershell
   git rev-parse --show-toplevel
   git branch --show-current
   git branch -a -vv
   git status --short --branch
   git remote get-url origin
   git config --local --get-all remote.origin.fetch
   git ls-remote --heads origin
   ```
   - If no Git repository exists in the current project, stop and inform the user.
   - Note if `remote.origin.fetch` only tracks a single branch. Do not silently rewrite `remote.origin.fetch` without informing the user.

2. **Execute the requested branch operation safely**

   - **List / inspect**: Summarize local branches, upstream mappings, and all remote branches (`git ls-remote --heads origin`).
   - **Create a new branch** (e.g., `feature/<name>`, `fix/<name>`):
     - Confirm base branch (defaults to `<current>`).
     - Ensure branch name matches a clean convention (`feature/...`, `fix/...`, `chore/...`).
     - Run `git switch -c <new-branch>` (or fetch base ref first if branching from a remote-only branch).
     - Do **not** push automatically unless requested; when pushing for the first time, confirm and run `git push -u origin <new-branch>`.
   - **Switch branch**:
     - If there are uncommitted local changes that could conflict or carry over unexpectedly, stop and ask whether to stash (`git stash push -m "..."`), commit (`git-push`), or abort.
     - If `<target>` exists locally: `git switch <target>`.
     - If `<target>` exists only on `origin` and is missing from `remote.origin.fetch`:
       - Ask before widening `remote.origin.fetch` to `+refs/heads/*:refs/remotes/origin/*`, **or** add just that refspec (`git config --add remote.origin.fetch "+refs/heads/<target>:refs/remotes/origin/<target>"`), then `git fetch origin <target>` and `git switch --track origin/<target>`.
   - **Delete / clean up merged branch**:
     - Never delete the currently checked-out branch, `main`, or `develop` without explicit double confirmation.
     - Verify whether the branch is merged before using `git branch -d <name>` (prefer `-d`, never `-D` unless the user explicitly confirms discarding unmerged commits).
     - For remote deletion (`git push origin --delete <name>`), always ask for explicit confirmation first.

3. **Verify and report result**
   Run:
   ```powershell
   git branch -a -vv
   git status --short --branch
   ```
   Summarize concisely in Korean:
   - 수행한 작업(목록 조회 / 생성 / 전환 / 삭제)
   - 현재 브랜치(`<current>`), upstream 추적 상태, `remote.origin.fetch` 변경 여부
   - 다음 권장 동작 (예: 첫 푸시 시 `git push -u origin <branch>` 또는 `git-status`)
````
