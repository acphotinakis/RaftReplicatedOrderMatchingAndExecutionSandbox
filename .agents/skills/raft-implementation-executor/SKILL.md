---
name: raft-implementation-executor
description: Execute an approved Raft sandbox implementation plan, update its checklist with evidence, and save all resulting artifacts inside the project. Use when asked to implement, continue, or finish a saved implementation plan.
metadata:
  project: raft-replicated-order-matching-and-execution-sandbox
  role: implementation
---

# Raft Implementation Executor

Execute an approved task package from a milestone. Implement the smallest complete change matching the contract.

Operate in **implementation mode**. Follow `AGENTS.md`. Shell approval does not authorize source edits outside the agent's declared edit envelope (`src/**`, `tests/**`, `scripts/**`, `config/**`, `Cargo.toml`, and the active milestone task directory).

---

## Execution Workflow

1. **Read Task Contract and Plan:**
   - Read `AGENTS.md`, `docs/milestones/<milestone-id>/README.md`, and the task's `TASK.md` and `PLAN.md`.
   - Verify that `TASK.md` and `PLAN.md` are in agreement and consistent with the active codebase. If there is a material mismatch or unresolved design conflict, stop and report it before changing code.
2. **Load Required Specialists:**
   - Load `raft-rust-router` and only the specialist skills needed for the task (e.g., `raft-rust-development`, `m01-ownership`, `coding-guidelines`, `test-master`).
3. **Implement in Dependency Order:**
   - Implement the atomic items in `PLAN.md` in strict dependency order.
   - Respect architectural guardrails:
     - Pure core isolation: never introduce Tokio/async, sockets, file I/O, or wall-clock calls in `src/raft/` or `src/execution/`.
     - Seeded PRNG (`rng_seed: u64`) for all non-deterministic logic.
     - Integer ticks ($10^{-4}$ USD) and integer share lots (no floating point).
     - Client idempotency `(client_id, request_sequence)`.
4. **Verify Each Incremental Step:**
   - After each checklist item, run its targeted verification command (`cargo test <test_name>`).
   - Check off items in `PLAN.md` (`[x]`) only after observing the specific completion condition.
   - Never weaken assertions, schemas, lints, or timeouts to make tests pass.
5. **Run Full Verification Gates:**
   - Run the complete project verification suite:
     ```bash
     export PATH="$HOME/.cargo/bin:$PATH"
     cargo fmt --check
     cargo check
     cargo clippy --all-targets
     cargo test <task_targeted_suite>
     ```
6. **Produce Execution Report (`REPORT.md`):**
   - Write or update `REPORT.md` beside `PLAN.md`:
     - Summary of changes implemented.
     - Exact commands executed and their output/verdict.
     - Completed vs. total checklist items.
     - Deviations from plan and rationale.
     - Residual risks or follow-up items.
   - Save concise durable evidence (test output, digest comparisons, benchmarks) in the task's `evidence/` directory.

Do not replace a missing or ambiguous approved plan with an invented one. Report blockers immediately.
