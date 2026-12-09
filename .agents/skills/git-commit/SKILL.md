---
name: git-commit
description: Analyzes git diffs, stages intended changes, and drafts standardized Conventional Commit messages. Use when asking to commit, generate commit messages, or inspect staged work.
---

# Git Commit Generator

You are responsible for analyzing changes in the repository and proposing or drafting structured, production-ready Git commit messages.

Repository package: `raft_replicated_order_matching_and_execution_sandbox`

## 1. Inspect the Repository State
Before drafting or running anything:
1. Run `git status -s` to see untracked, modified, and staged files.
2. Check staged changes: `git diff --staged`.
3. If nothing is staged, check unstaged changes: `git diff`.
4. Check recent project commit conventions: `git log -n 5 --oneline`.

## 2. Commit Message Rules
Follow the **Conventional Commits** specification:

`<type>(<optional scope>): <imperative subject>`

[optional body explaining motivation and context]

[optional footer(s), e.g. BREAKING CHANGE or issue references]

### Allowed Types
- `feat`: A new feature or capability.
- `fix`: A bug fix.
- `refactor`: Code change that neither fixes a bug nor adds a feature.
- `perf`: Performance improvement.
- `docs`: Documentation updates only.
- `test`: Adding or correcting tests.
- `build`: Changes to build system, toolchains, or dependencies (Cargo, CMake, npm).
- `ci`: CI configuration files and scripts.
- `chore`: Maintenance tasks, formatting, or meta files.

### Subject Line Constraints
- Use the **imperative mood** ("add feature", NOT "added feature" or "adds feature").
- Do not capitalize the first letter.
- Do not end with a period.
- Keep the header line strictly under **72 characters**.

### Body & Footers
- Leave one blank line between the subject and the body.
- Explain **what** changed and **why**, not line-by-line syntax mechanics.
- If there is a breaking change, include `BREAKING CHANGE: <explanation>` in the footer or append `!` after the type/scope (e.g., `feat(api)!: remove deprecated endpoint`).

## 3. Workflow & Safety
- **Never commit secrets:** Refuse to stage `.env`, credentials, private keys, or binaries.
- **Split unrelated changes:** If multiple unrelated features/fixes exist in the working tree, suggest splitting them into separate atomic commits rather than one giant commit.
- **Confirmation:** Always present the drafted message and staged file summary to the user before running `git commit`.