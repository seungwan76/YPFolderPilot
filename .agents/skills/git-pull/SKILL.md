---
name: git-pull
description: >-
  Pulls the latest changes for the FolderPilot (YPFolderPilot) repository from
  https://github.com/seungwan76/YPFolderPilot.git (origin/main).
  Use this skill whenever the user says "git-pull" or asks to pull/sync
  latest code from GitHub into this project.
---

# `git-pull` Workflow (YPFolderPilot)

Pull the latest commits from `https://github.com/seungwan76/YPFolderPilot.git` (`origin/main`) safely without losing local work.

## Steps

1. **Check repository state**
   - Run `git status --short` and `git remote -v`.
   - Confirm `origin` points to `https://github.com/seungwan76/YPFolderPilot.git`.
2. **Protect uncommitted local changes**
   - If there are modified or untracked files that could conflict with incoming changes, do **not** discard them silently (`git reset --hard` / `git checkout -- .` are forbidden unless explicitly requested).
   - Inform the user or ask before stashing if a conflict risk exists.
3. **Fetch & pull from `origin/main`**
   - Run `git pull origin main` (requires network access outside the sandbox if sandbox blocks network).
   - If the branch diverged, report the conflict clearly and ask how the user wants to resolve it (rebase vs merge) rather than force-overwriting.
4. **Verify & summarize**
   - Run `git log -n 3 --oneline` and `git status --short`.
   - Report the pulled commit hash/message and a brief summary of updated files in Korean.
   - Do not modify or delete local `.env`, `.env.local`, SQLite DB/log files, or `target/` build outputs.
