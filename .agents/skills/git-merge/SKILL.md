---
name: git-merge
description: >-
  Safely merges or promotes the current YPFolderPilot branch into a target branch
  (e.g., feature/* -> develop -> main) with diff review, optional test
  verification, conflict guards, and fast-forward or merge-commit confirmation.
  Use this skill whenever the user says "git-merge", "/git-merge",
  "git-promote", or asks to merge one branch into another.
---

# git-merge (YPFolderPilot)

Safely integrate changes from a source branch (`<source>`, defaulting to the current branch) into a target branch (`<target>`, e.g., `develop` or `main`) on `https://github.com/seungwan76/YPFolderPilot.git`.

## Target Repository
- Remote: `origin` (`https://github.com/seungwan76/YPFolderPilot.git`)
- Source branch: User-specified or detected via `git branch --show-current` (`<source>`)
- Target branch: Always confirm explicitly with the user if not specified (e.g., `develop` or `main`)

## Steps

1. **Locate the Git repository, verify branches, and protect local work**
   Run inside the workspace (if the workspace root is not a Git repository itself, check whether a project subfolder such as `YPFolderPilot/` contains `.git` and run commands there):
   ```powershell
   git rev-parse --show-toplevel
   git branch --show-current
   git status --short --branch
   git remote get-url origin
   git ls-remote --heads origin
   ```
   - If no Git repository exists in the current project, stop and inform the user.
   - Verify `origin` points to `https://github.com/seungwan76/YPFolderPilot.git`. If missing or different, stop and confirm.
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
   - Note if `src/`, `crates/`, or `src-tauri/` files changed so tests can be verified.

3. **Run pre-merge verification (when code changed)**
   - If `src/`, `crates/`, or `src-tauri/` files are included in the diff (or when merging into `main`), run:
     ```powershell
     npm run typecheck && npm run lint
     # If crates/ or src-tauri/ changed:
     cargo test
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
   - `src/`, `crates/`, or `src-tauri/` 변경 시 `npm run build` or `npm run build:win` can be run to refresh the Windows build. 안내
