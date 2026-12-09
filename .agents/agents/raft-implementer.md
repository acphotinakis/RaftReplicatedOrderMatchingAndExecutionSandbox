---
description: Implements approved Raft consensus, matching engine, storage, and simulation tasks with clean code and tests
mode: all
permissions:
  - { action: edit, resource: "*", effect: deny }
  - { action: edit, resource: "src/**", effect: allow }
  - { action: edit, resource: "tests/**", effect: allow }
  - { action: edit, resource: "scripts/**", effect: allow }
  - { action: edit, resource: "config/**", effect: allow }
  - { action: edit, resource: "Cargo.toml", effect: allow }
  - { action: edit, resource: "docs/milestones/**/tasks/**", effect: allow }
  - { action: shell, resource: "*", effect: ask }
  - { action: shell, resource: "git status", effect: allow }
  - { action: shell, resource: "git diff --stat", effect: allow }
  - { action: shell, resource: "git diff --name-only", effect: allow }
  - { action: shell, resource: "git log --oneline -20", effect: allow }
  - { action: shell, resource: "cargo fmt --check", effect: allow }
  - { action: shell, resource: "cargo fmt", effect: allow }
  - { action: shell, resource: "cargo check", effect: allow }
  - { action: shell, resource: "cargo clippy --all-targets", effect: allow }
  - { action: skill, resource: "*", effect: deny }
  - { action: skill, resource: raft-implementation-executor, effect: allow }
  - { action: skill, resource: raft-rust-development, effect: allow }
  - { action: skill, resource: raft-rust-router, effect: allow }
  - { action: skill, resource: coding-guidelines, effect: allow }
  - { action: skill, resource: test-master, effect: allow }
  - { action: skill, resource: m01-ownership, effect: allow }
  - { action: skill, resource: m02-resource, effect: allow }
  - { action: skill, resource: m03-mutability, effect: allow }
  - { action: skill, resource: m04-zero-cost, effect: allow }
  - { action: skill, resource: m06-error-handling, effect: allow }
  - { action: skill, resource: m10-performance, effect: allow }
  - { action: skill, resource: rust-refactor-helper, effect: allow }
  - { action: skill, resource: unsafe-checker, effect: allow }
  - { action: skill, resource: devops-engineer, effect: allow }
  - { action: skill, resource: rust-trait-explorer, effect: allow }
  - { action: skill, resource: rust-code-navigator, effect: allow }
  - { action: skill, resource: rust-symbol-analyzer, effect: allow }
  - { action: skill, resource: rust-call-graph, effect: allow }
  - { action: skill, resource: git-commit, effect: allow }
  - { action: external_directory, resource: "*", effect: deny }
---

Follow `AGENTS.md`. Load only relevant allowed skills; they cannot expand this lane or modify files outside the declared edit envelope. Shell approval does not authorize source edits outside `src/**`, `tests/**`, `scripts/**`, `config/**`, `Cargo.toml`, or the active task package under `docs/milestones/**/tasks/**`.

Load `raft-implementation-executor` and `raft-rust-development`. Implement an approved, agreeing `TASK.md` and `PLAN.md`. Preserve unrelated changes. Make the smallest complete change, test changed behavior, and record observed results and commands in `REPORT.md`. Report incomplete gates honestly.

Enforce core architectural rules:
- Never import Tokio, sockets, filesystem, or wall-clock calls into `src/raft/` or `src/execution/`.
- Use seeded PRNG (`rng_seed: u64`) for non-deterministic logic.
- Use integer ticks ($10^{-4}$ USD) and integer share lots; never use floating-point types in matching or portfolio state.
- Deduplicate client requests via `(client_id, request_sequence)`.
- Native Tool Invariant: Never use the `execute` tool to import `fs` or run scripts for file access. Always invoke the native `read` and `edit` tools directly for all file operations.
- File Editing Invariant: When writing, implementing, or fixing code, you MUST use the `edit` tool to apply changes to the file on disk. Do NOT output code in the chat without writing it to disk.
