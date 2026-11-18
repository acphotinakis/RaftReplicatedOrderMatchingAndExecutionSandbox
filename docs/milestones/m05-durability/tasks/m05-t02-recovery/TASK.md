# m05-t02: Recover validated logs without inventing commitment

- Milestone: m05
- State: Proposed
- Dependencies: m05-t01
- [Task map](../../TASK-MAP.md)

## Goal

Recover validated logs without inventing commitment.

## Scope and authority

In scope: raft-design.md §10.4–10.5; limitations.md §4.3. Out of scope: successor tasks, snapshots, membership changes and unrelated ingestion/plotting rewrites. Planner-only documentation edits do not authorize changes outside the active role.

## Deliverables

- `src/storage/recovery.rs`
- `tests/raft_recovery.rs`

Paths that do not yet exist are proposed output locations, not current implementation evidence.

## Observable exit criteria

Every byte-cut tail fixture yields approved prefix or refusal; mid-log corruption refuses startup; term/vote restored while commit/apply start at zero.

Guarantee traceability: G1, G3, G4. Use the exact commands and inspection gates in [PLAN.md](PLAN.md); retain revision, nonzero test listing and outputs in REPORT.md/evidence. Reviewer READY and verifier PASS are prerequisites for acceptance. All dependencies must already be accepted.
