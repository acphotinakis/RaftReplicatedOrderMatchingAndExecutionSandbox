# m03-t02: Implement append, heartbeat checks, and suffix repair

- Milestone: m03
- State: Proposed
- Dependencies: m03-t01
- [Task map](../../TASK-MAP.md)

## Goal

Implement append, heartbeat checks, and suffix repair.

## Scope and authority

In scope: raft-design.md §8.5, §8.7. Out of scope: successor tasks, snapshots, membership changes and unrelated ingestion/plotting rewrites. Planner-only documentation edits do not authorize changes outside the active role.

## Deliverables

- `src/raft/log.rs`
- `src/raft/replication.rs`
- `src/raft/rpc.rs`
- `tests/raft_replication.rs`

Paths that do not yet exist are proposed output locations, not current implementation evidence.

## Observable exit criteria

Empty AppendEntries undergo prefix checks; only real conflicts truncate; committed entries never truncate; stale replies cannot invent match progress.

Guarantee traceability: G1, G5. Use the exact commands and inspection gates in [PLAN.md](PLAN.md); retain revision, nonzero test listing and outputs in REPORT.md/evidence. Reviewer READY and verifier PASS are prerequisites for acceptance. All dependencies must already be accepted.
