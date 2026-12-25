---
name: git-undo
description: >-
  Safely undoes recent Git actions in YPFolderPilot (unstaging files, reverting
  file edits, soft-resetting an unpushed commit, or creating a revert commit
  for an already-pushed commit) without destructive history rewrites. Use this
  skill whenever the user says "git-undo", "/git-undo", "git-rollback", or
  asks to undo/revert a recent staging, commit, or push safely.
---

# git-undo (YPFolderPilot)

Undo recent staging, local edits, unpushed commits, or pushed commits safely while preventing accidental data loss.

## Target Repository
- Remote: `origin` (`https://github.com/seungwan76/YPFolderPilot.git`)
- Branch: Detected dynamically via `git branch --show-current` (`<branch>`)
- Safety policy: **Never** run `git reset --hard`, `git clean -fd`, or `git push --force` unless the user explicitly demands it after seeing exactly what will be lost.

## Steps

1. **Locate the Git repository and inspect current state**
   Run inside the workspace (if the workspace root is not a Git repository itself, check whether a project subfolder such as `YPFolderPilot/` contains `.git` and run commands there):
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
