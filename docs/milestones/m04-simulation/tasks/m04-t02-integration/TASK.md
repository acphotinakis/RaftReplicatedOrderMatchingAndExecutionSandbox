# m04-t02: Wire committed application and retrying clients

- Milestone: m04
- State: Proposed
- Dependencies: m04-t01
- [Task map](../../TASK-MAP.md)

## Goal

Wire committed application and retrying clients.

## Scope and authority

In scope: execution-model.md §1, §10–11; raft-design.md §8.9. Out of scope: successor tasks, snapshots, membership changes and unrelated ingestion/plotting rewrites. Planner-only documentation edits do not authorize changes outside the active role.

## Deliverables

- `src/simulator/cluster.rs`
- `src/client/mod.rs`
- `src/lib.rs`
- `tests/cluster_simulation.rs`

Paths that do not yet exist are proposed output locations, not current implementation evidence.

## Observable exit criteria

Genesis and market events enter log; only committed entries apply; retry after response loss yields one logical order and original outcome at successor.

Guarantee traceability: G1, G2, G4, G5. Use the exact commands and inspection gates in [PLAN.md](PLAN.md); retain revision, nonzero test listing and outputs in REPORT.md/evidence. Reviewer READY and verifier PASS are prerequisites for acceptance. All dependencies must already be accepted.
