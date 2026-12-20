---
name: git-push
description: >-
  Safely validates, stages, commits, and pushes completed FolderPilot (YPFolderPilot) work to
  https://github.com/seungwan76/YPFolderPilot.git (origin/main).
  Use this skill whenever the user says "git-push" or asks to commit and push
  project changes to GitHub.
---

# `git-push` Workflow (YPFolderPilot)

Safely commit and push local changes to `https://github.com/seungwan76/YPFolderPilot.git` (`origin/main`).

## Steps

1. **Check remote and working tree**
   - Run `git remote -v` (confirm `origin` is `https://github.com/seungwan76/YPFolderPilot.git`) and `git status`.
   - If there are no changes to commit and local `main` is already up to date with `origin/main`, report that there is nothing to push and stop.
2. **Safety & secret verification before staging/committing**
   - Confirm `.gitignore` still excludes `.env`, `.env.local`, `node_modules/`, `dist/`, `target/`, `*.log`, `.tauri/`, `*.db`, `*.db-wal`, `*.db-shm`, `.vscode/`, and `.idea/` (while keeping `.env.example` tracked).
   - Stage changes with `git add -A`.
   - Inspect `git status --short` and verify:
     - No `.env`, `.env.local`, `target/`, `node_modules/`, `dist/`, local SQLite DB (`*.db*`), log file, or personal data/backup is staged.
     - No staged text file contains a hardcoded Google API key (`AIza[0-9A-Za-z_-]{20,}`) or real `GEMINI_API_KEY=` value (placeholders in `.env.example` and docs are OK).
     - No staged file exceeds 100 MB (GitHub limit).
3. **Commit**
   - Create a concise, descriptive commit message summarizing the actual changes (e.g., `fix: ...`, `feat: ...`, `chore: ...`). If the user supplied a commit message, use it.
   - Run `git commit -m "<message>"`.
4. **Push & verify**
   - Run `git push origin main` (requires network access outside the sandbox if sandbox blocks network).
   - Never use `git push --force` unless the user explicitly asks to rewrite history.
   - If rejected because `origin/main` is ahead, stop and report it (or pull cleanly only when safe without overwriting remote work).
   - Verify with `git ls-remote origin` and `git status --short`.
   - Report the commit hash, commit message, changed files, and GitHub URL (`https://github.com/seungwan76/YPFolderPilot`) in Korean.
