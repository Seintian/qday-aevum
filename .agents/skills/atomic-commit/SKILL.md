---
name: atomic-commit
description: >-
  Use this skill whenever preparing git commits to guarantee atomic, single-concern
  changesets with optimal Conventional Commit messages and passing pre-commit gates.
---

# Atomic Commit Procedure

## Steps
1. Inspect workspace changes concisely:
   `git status --short && git diff --stat`
2. Verify all changes belong to **one logical unit** (e.g., a single module, refactor, docs sync, or bug fix). If multiple concerns exist, stage selectively with `git add <files>` (or `git add -p`) into separate commits.
3. Run the deterministic local quality gate before committing:
   `./scripts/check-all.sh`
4. Draft a Conventional Commit message:
   - Header: `<type>(<scope>): <imperative summary>` (`<= 72` chars, no trailing period).
   - Allowed types: `feat`, `fix`, `refactor`, `docs`, `test`, `perf`, `build`, `ci`, `chore`.
   - Body (when non-trivial): explain **why** the change was made, root cause fixed, and architectural impact.
5. Commit without bypassing hooks (`git commit -m "..."` — never use `--no-verify`).
6. Verify clean history: `git log -n 3 --oneline`.
