# m04-t01: Build seeded simulator and memory adapters

- Milestone: m04
- State: Proposed
- Dependencies: m02, m03
- [Task map](../../TASK-MAP.md)

## Goal

Build seeded simulator and memory adapters.

## Scope and authority

In scope: architecture.md §7–8; experiments.md §7.1. Out of scope: successor tasks, snapshots, membership changes and unrelated ingestion/plotting rewrites. Planner-only documentation edits do not authorize changes outside the active role.

## Deliverables

- `src/simulator/mod.rs`
- `src/simulator/network.rs`
- `src/simulator/storage.rs`
- `src/lib.rs`
- `tests/simulator_replay.rs`

Paths that do not yet exist are proposed output locations, not current implementation evidence.

## Observable exit criteria

Event priority includes stable tie-break; drops/duplicates/reordering and asymmetric partitions replay identically from seed; memory crash loses unsynced writes only by explicit model.

Guarantee traceability: G1, G2, G4, G5. Use the exact commands and inspection gates in [PLAN.md](PLAN.md); retain revision, nonzero test listing and outputs in REPORT.md/evidence. Reviewer READY and verifier PASS are prerequisites for acceptance. All dependencies must already be accepted.
