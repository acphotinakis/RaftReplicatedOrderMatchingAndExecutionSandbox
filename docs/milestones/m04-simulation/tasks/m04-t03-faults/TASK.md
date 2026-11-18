# m04-t03: Run protocol fault matrix and bounded formal model

- Milestone: m04
- State: Proposed
- Dependencies: m04-t02
- [Task map](../../TASK-MAP.md)

## Goal

Run protocol fault matrix and bounded formal model.

## Scope and authority

In scope: experiments.md §5–6; raft-design.md §11–12. Out of scope: successor tasks, snapshots, membership changes and unrelated ingestion/plotting rewrites. Planner-only documentation edits do not authorize changes outside the active role.

## Deliverables

- `tests/simulation_faults.rs`
- `scripts/tla/raft.tla`
- `scripts/tla/raft.cfg`
- `scripts/check_model.sh`
- `Cargo.toml`

Paths that do not yet exist are proposed output locations, not current implementation evidence.

## Observable exit criteria

F01,F02,F05–F10,F12,F14 pass under simulated storage assumptions; every failure records seed/history; bounded model checks declared invariants with retained TLC output.

Guarantee traceability: G1, G2, G4, G5. Use the exact commands and inspection gates in [PLAN.md](PLAN.md); retain revision, nonzero test listing and outputs in REPORT.md/evidence. Reviewer READY and verifier PASS are prerequisites for acceptance. All dependencies must already be accepted.
