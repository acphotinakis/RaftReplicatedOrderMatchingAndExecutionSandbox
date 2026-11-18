# m03-t03: Implement safe commitment, no-op and ordered delivery

- Milestone: m03
- State: Proposed
- Dependencies: m03-t02
- [Task map](../../TASK-MAP.md)

## Goal

Implement safe commitment, no-op and ordered delivery.

## Scope and authority

In scope: raft-design.md §8.6, §8.8–9. Out of scope: successor tasks, snapshots, membership changes and unrelated ingestion/plotting rewrites. Planner-only documentation edits do not authorize changes outside the active role.

## Deliverables

- `src/raft/core.rs`
- `src/raft/replication.rs`
- `tests/raft_commit.rs`

Paths that do not yet exist are proposed output locations, not current implementation evidence.

## Observable exit criteria

Self counts only after persistence completion; direct commitment requires current term; leader no-op advances prior prefix; applies remain contiguous without duplicate in-flight delivery.

Guarantee traceability: G1, G5. Use the exact commands and inspection gates in [PLAN.md](PLAN.md); retain revision, nonzero test listing and outputs in REPORT.md/evidence. Reviewer READY and verifier PASS are prerequisites for acceptance. All dependencies must already be accepted.
