---
name: git-branch-sync
description: >-
  Propagates a specific commit or shared files (such as .agents/skills/,
  .agents/rules/, or docs) from the current YPFolderPilot branch to selected or
  all remote branches on https://github.com/seungwan76/YPFolderPilot.git safely via fast-forward or isolated cherry-pick.
  Use this skill whenever the user says "git-branch-sync", "/git-branch-sync", or
  asks to apply a commit or common files across multiple/all branches.
---

# git-branch-sync (YPFolderPilot)

Safely propagate a commit or shared file change from the current branch (`<source-branch>`) to selected target branches (or all remote branches) on `https://github.com/seungwan76/YPFolderPilot.git` without leaving the user's current working tree in a dirty or switched state.

## Target Repository
- Remote: `origin` (`https://github.com/seungwan76/YPFolderPilot.git`)
- Source branch: Detected dynamically via `git branch --show-current` (`<source-branch>`)
- Target branches: User-specified list, or all remote branches from `git ls-remote --heads origin` except `<source-branch>`

## Steps

1. **Locate the Git repository, verify source branch, and inspect scope**
   Run inside the workspace (if the workspace root is not a Git repository itself, check whether a project subfolder such as `YPFolderPilot/` contains `.git` and run commands there):
   ```powershell
   git rev-parse --show-toplevel
   git branch --show-current
   git status --short --branch
   git remote get-url origin
   git ls-remote --heads origin
   ```
   - If no Git repository exists in the current project, stop and inform the user.
   - Verify `origin` points to `https://github.com/seungwan76/YPFolderPilot.git`. If missing or different, stop and confirm with the user.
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
