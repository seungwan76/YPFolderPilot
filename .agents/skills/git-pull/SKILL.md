---
name: git-pull
description: >-
  Pulls the latest changes for the current local branch of the FolderPilot (YPFolderPilot)
  repository from https://github.com/seungwan76/YPFolderPilot.git (origin/<current-branch>).
  Use this skill whenever the user says "git-pull" or asks to pull/sync
  latest code from GitHub into this project.
---

# `git-pull` Workflow (YPFolderPilot)

Pull the latest commits from `https://github.com/seungwan76/YPFolderPilot.git` (`origin/<current-branch>`) safely without losing local work.

## Steps

1. **Locate the Git repository, detect the current branch, and check state**
   - Run inside the workspace (if the workspace root is not a Git repository itself, check whether a project subfolder such as `YPFolderPilot/` contains `.git` and run commands there):
     ```powershell
     git rev-parse --show-toplevel
     git branch --show-current
     git status --short --branch
     git remote -v
     ```
   - If no Git repository exists in the current project, stop and inform the user.
   - Save the output of `git branch --show-current` as `<branch>`. If it is empty (detached `HEAD`), stop and ask the user which branch to pull.
   - Confirm `origin` points to `https://github.com/seungwan76/YPFolderPilot.git`. If missing or different, stop and confirm with the user before changing remotes.
   - Optionally check the configured upstream with `git rev-parse --abbrev-ref --symbolic-full-name "@{u}"`; if it differs from `origin/<branch>`, report the mismatch and confirm with the user before pulling.
2. **Protect uncommitted local changes**
   - If there are modified or untracked files that could conflict with incoming changes, do **not** discard them silently (`git reset --hard` / `git checkout -- .` are forbidden unless explicitly requested).
   - Inform the user or ask before stashing if a conflict risk exists.
3. **Fetch & pull from `origin <branch>`**
   - Run `git pull --ff-only origin <branch>` (requires network access outside the sandbox if sandbox blocks network).
   - If `--ff-only` fails because the branch diverged, report the conflict clearly and ask how the user wants to resolve it (rebase vs merge) rather than force-overwriting.
4. **Verify & summarize**
   - Run `git log -n 3 --oneline` and `git status --short`.
   - Report the target branch (`<branch>`), pulled commit hash/message, and a brief summary of updated files in Korean.
   - Do not modify or delete local `.env`, `.env.local`, SQLite DB/log files, or `target/` build outputs.
