---
name: git-status
description: >-
  Performs a read-only inspection of the current YPFolderPilot Git repository,
  checked-out branch, upstream tracking status, all remote branch heads,
  and potential secret/user-data/large-file risks. Use this skill whenever the
  user says "git-status", "/git-status", "git-check", or asks to inspect the
  current Git state and branch sync status safely.
---

# git-status (YPFolderPilot)

Inspect the local working tree, current branch, upstream alignment, all remote branch positions, and staging safety risks without modifying any files or refs.

## Target Repository
- Remote: `origin` (`https://github.com/seungwan76/YPFolderPilot.git`)
- Mode: **Read-only** (never runs `add`, `commit`, `push`, `pull`, `reset`, `checkout`, or `stash`)

## Steps

1. **Locate the Git repository and inspect local state**
   Run inside the workspace (if the workspace root is not a Git repository itself, check whether a project subfolder such as `YPFolderPilot/` contains `.git` and run commands there):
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
   - Sensitive / local runtime / build patterns: .env, .env.local, node_modules/, dist/, target/, src-tauri/target/, *.log, .tauri/, *.db, *.db-wal, *.db-shm, *.exe, *.msi, .vscode/, .idea/ (keeping .env.example tracked), hardcoded Google API keys (AIza[0-9A-Za-z_-]{20,}) or real GEMINI_API_KEY= values
   - Large files exceeding 100 MB (GitHub limit) using `Get-Item` on changed/untracked files if present
   - If `.agents/skills/` contains pending changes, mention them explicitly.

4. **Report result**
   Summarize concisely in Korean:
   - Git 저장소 루트, 원격 URL 일치 여부, 현재 브랜치(`<branch>`) 및 upstream 상태
   - 작업 트리 상태 (staged / unstaged / untracked 파일 요약)
   - 원격 전체 브랜치 해시 목록 및 현재 브랜치 동기화 상태(최신 / ahead / behind / 분기)
   - 보안·용량·추적 설정(`remote.origin.fetch`) 주의 사항 (없으면 이상 없음 표시)
   - 상황에 맞는 다음 추천 스킬 (예: `git-pull`, `git-push`, `git-branch-sync`, `git-merge`)
