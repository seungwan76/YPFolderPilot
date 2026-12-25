---
name: git-branch
description: >-
  Safely creates, switches, lists, and cleans up branches in YPFolderPilot while
  handling single-branch fetch refspecs and protecting uncommitted local work.
  Use this skill whenever the user says "git-branch", "/git-branch", or asks
  to create, switch, inspect, or delete Git branches.
---

# git-branch (YPFolderPilot)

Manage local and remote branches safely on `https://github.com/seungwan76/YPFolderPilot.git`, accounting for single-branch `remote.origin.fetch` configurations.

## Target Repository
- Remote: `origin` (`https://github.com/seungwan76/YPFolderPilot.git`)
- Current branch: Detected dynamically via `git branch --show-current` (`<current>`)

## Steps

1. **Locate the Git repository and inspect branch configuration**
   Run inside the workspace (if the workspace root is not a Git repository itself, check whether a project subfolder such as `YPFolderPilot/` contains `.git` and run commands there):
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
