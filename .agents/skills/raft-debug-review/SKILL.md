---
name: raft-debug-review
description: Diagnose Raft consensus, deterministic execution, and storage failures or review defined diffs for correctness, regressions, and safety invariants. Use for debugging and code review without editing source.
metadata:
  project: raft-replicated-order-matching-and-execution-sandbox
  role: debugging-review
---

# Raft Debugging and Code Review

Operate strictly **read-only**. Establish the review boundary before inspecting details: staged diff, working tree diff, named task package, failing test command, or explicit file list. **Do not modify product code or test files.**

---

## Debugging Workflow

1. **Reproduce the Smallest Failing Case:** Run targeted tests (`cargo test <test_name>`) with backtraces enabled if necessary (`RUST_BACKTRACE=1`).
2. **Trace Across Layer Seams:**
   - **Consensus vs. State Machine:** Determine whether a divergence is caused by Raft log disagreement or a non-deterministic transition in the state machine.
   - **Pure Core vs. I/O Adapters:** Ensure the pure core receives deterministic inputs; verify that timers and sockets reside strictly in outer adapters.
   - **WAL & Persistence:** Trace recovery failures to serialization headers, length prefixes, or checksum mismatches.
3. **Distinguish Observed Facts from Hypotheses:** Document exact error logs, exit codes, and component state digests before hypothesizing root causes.
4. **Recommend the Smallest Fix:** Provide concrete code suggestions and a minimal reproduction test case. Do not apply fixes directly.

---

## Code Review Standards

Evaluate changes against project invariants:
1. **Consensus Safety (Ongaro 2014, Figure 2):**
   - Election safety: at most one leader per term.
   - Log Matching Property: identical index and term implies identical prefix.
   - Leader Completeness: committed entries present in future leaders.
   - Commitment rule: leader only commits entries from its current term by counting a majority.
2. **Deterministic State Machine Execution (Schneider 1990):**
   - Identical committed entries applied in the same sequence must produce identical SHA-256 state digests ($\Delta D = 0$).
   - Reject any floating-point arithmetic (`f32`, `f64`) in matching or portfolio logic.
   - Reject any unseeded randomness or wall-clock usage (`Utc::now()`, `SystemTime`) in `src/raft/` or `src/execution/`.
3. **Client Session Deduplication:**
   - Every state change carries `(client_id, request_sequence)`.
   - Cached outcomes must be returned on retries without duplicate execution.
4. **Error Handling & Code Hygiene:**
   - Explicit domain errors via `thiserror`; no `unwrap()` or `expect()` in core paths.
   - Clean docstrings (`#![warn(missing_docs)]`).
   - Clean linting (`cargo clippy --all-targets`).

---

## Output Contract

Report findings prioritized by severity:
- **CRITICAL:** Consensus violation, state divergence across replicas, data loss, panic in core path, or security issue.
- **HIGH:** Non-deterministic transition, unhandled crash recovery case, missing deduplication, or concurrency race.
- **MEDIUM:** Incomplete test coverage, improper error propagation, missing docstrings, or suboptimal allocation in hot loop.
- **LOW:** Code style inconsistency, minor naming improvements, or non-blocking comments.

Each finding must specify:
1. Exact `path/to/file.rs:line_number`.
2. Observed or potential impact.
3. Minimal recommended fix or regression test.

Conclude the report with an unambiguous status: **`READY`**, **`NEEDS REVISION`**, or **`BLOCKED`**.
