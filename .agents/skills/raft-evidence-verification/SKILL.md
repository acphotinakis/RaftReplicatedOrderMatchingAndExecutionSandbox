---
name: raft-evidence-verification
description: Verify a Raft sandbox task against its plan, exit criteria, and consensus/execution invariants, run required gates, and preserve concise durable evidence. Use after implementation or before milestone closure.
metadata:
  project: raft-replicated-order-matching-and-execution-sandbox
  role: verification
---

# Raft Evidence Verification

Verify claims and test outputs; do not implement fixes or modify source code.

Operate in **verification mode**. You may write execution reports and durable evidence only within the active task directory under `docs/milestones/<milestone-id>/tasks/<task-id>/`.

---

## Verification Workflow

1. **Read Task Authority & Plan:**
   - Read the milestone brief (`README.md`), task contract (`TASK.md`), implementation plan (`PLAN.md`), and execution report (`REPORT.md`).
   - Confirm that the working-tree is clean or contains only the changes declared for this task.
2. **Execute Required Verification Gates:**
   - Run the exact required project gates:
     ```bash
     export PATH="$HOME/.cargo/bin:$PATH"
     cargo fmt --check
     cargo check
     cargo clippy --all-targets
     cargo test <task_targeted_test_suite>
     ```
   - A skipped or unavailable gate is never a pass.
3. **Verify Architectural Invariants & Exit Criteria:**
   - **Log Agreement ($G1$):** Confirm identical committed log sequences across replicas.
   - **Deterministic State ($G2$):** Confirm that canonical SHA-256 state digests match across all replicas ($\Delta D = 0$).
   - **Durability ($G3$):** Confirm that acknowledged requests survive crash/restart via WAL replay.
   - **Effectively-Once Execution ($G4$):** Confirm that duplicate client requests return cached responses without state side-effects.
   - **Conditional Liveness ($G5$):** Confirm that leader election and progress occur when a majority is available.
   - **Purity Check:** Verify no async/Tokio, socket, or wall-clock imports exist in `src/raft/` or `src/execution/`.
   - **Numeric Check:** Verify no floating-point arithmetic (`f32`, `f64`) is used in matching or portfolio logic.
4. **Preserve Durable Evidence:**
   - Save concise, reproducible test outputs, digest comparison matrices, or benchmark summaries under `docs/milestones/<milestone-id>/tasks/<task-id>/evidence/`.
   - Never commit raw secret tokens, private API keys, temporary binaries, or bloated gigabyte logs.
5. **Update Task Report & Issue Verdict:**
   - Update `REPORT.md` to reflect the observed verification outcomes.
   - Issue a final verdict:
     - **`PASS`**: All checklist items completed, all gates passed, and all exit criteria satisfied with durable evidence.
     - **`FAIL`**: One or more assertions, gates, or invariant checks failed.
     - **`BLOCKED`**: Prerequisites, test harnesses, or infrastructure dependencies are missing or broken.
