# m00-t02: Define shared command and outcome contracts

- Milestone: m00
- State: Proposed
- Dependencies: m00-t01
- [Task map](../../TASK-MAP.md)

## Goal

Define shared command and outcome contracts.

## Scope and authority

In scope: execution-model.md §2–4, §9. Out of scope: successor tasks, snapshots, membership changes and unrelated ingestion/plotting rewrites. Planner-only documentation edits do not authorize changes outside the active role.

## Deliverables

- `src/common/mod.rs`
- `src/common/types.rs`
- `src/execution/mod.rs`
- `src/execution/command.rs`
- `src/lib.rs`
- `Cargo.toml`

Paths that do not yet exist are proposed output locations, not current implementation evidence.

## Observable exit criteria

Newtypes reject invalid tick/lot bounds; versioned envelope round-trips canonically; same key with different payload has a defined outcome.

Guarantee traceability: G1, G2, G3, G4, G5. Use the exact commands and inspection gates in [PLAN.md](PLAN.md); retain revision, nonzero test listing and outputs in REPORT.md/evidence. Reviewer READY and verifier PASS are prerequisites for acceptance. All dependencies must already be accepted.
