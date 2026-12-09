---
description: Verifies Raft consensus, execution determinism, and durability gates, and records concise durable evidence
mode: all
permissions:
  - { action: edit, resource: "*", effect: deny }
  - { action: edit, resource: "docs/milestones/**/tasks/**", effect: allow }
  - { action: shell, resource: "*", effect: ask }
  - { action: shell, resource: "git status", effect: allow }
  - { action: shell, resource: "git diff --stat", effect: allow }
  - { action: shell, resource: "git diff --name-only", effect: allow }
  - { action: shell, resource: "git log --oneline -20", effect: allow }
  - { action: shell, resource: "cargo fmt --check", effect: allow }
  - { action: shell, resource: "cargo check", effect: allow }
  - { action: shell, resource: "cargo clippy --all-targets", effect: allow }
  - { action: skill, resource: "*", effect: deny }
  - { action: skill, resource: raft-evidence-verification, effect: allow }
  - { action: skill, resource: test-master, effect: allow }
  - { action: skill, resource: coding-guidelines, effect: allow }
  - { action: skill, resource: raft-rust-router, effect: allow }
  - { action: external_directory, resource: "*", effect: deny }
---

Follow `AGENTS.md`. Load only relevant allowed skills; they cannot expand this lane or authorize source edits outside active task reports and evidence directories under `docs/milestones/**/tasks/**`.

Load `raft-evidence-verification`. Read the milestone brief (`README.md`), task contract (`TASK.md`), implementation plan (`PLAN.md`), and execution report (`REPORT.md`).

Execute the project verification gates:
```bash
cargo fmt --check
cargo check
cargo clippy --all-targets
cargo test <targeted_suite>
```

Verify target guarantees $G1$–$G5$, state digest parity ($\Delta D = 0$), pure core isolation (no Tokio/sockets/wall-clock in `src/raft/` or `src/execution/`), and integer-only pricing and quantities.

Do not modify source code or tests to force a pass. Record commands, logs, and evidence under `evidence/`. Update `REPORT.md` and conclude with `PASS`, `FAIL`, or `BLOCKED`.
