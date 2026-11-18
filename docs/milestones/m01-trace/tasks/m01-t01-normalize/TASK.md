# m01-t01: Normalize raw records into exact integer events

- Milestone: m01
- State: Proposed
- Dependencies: m00
- [Task map](../../TASK-MAP.md)

## Goal

Normalize raw records into exact integer events.

## Scope and authority

In scope: experiments.md §2.2; execution-model.md §2. Out of scope: successor tasks, snapshots, membership changes and unrelated ingestion/plotting rewrites. Planner-only documentation edits do not authorize changes outside the active role.

## Deliverables

- `src/market/normalize.rs`
- `src/market/mod.rs`
- `tests/market_normalization.rs`

Paths that do not yet exist are proposed output locations, not current implementation evidence.

## Observable exit criteria

Representable decimal prices map exactly to ticks; invalid/nonrepresentable inputs fail; timestamps and tie order remain stable.

Guarantee traceability: G2, G4. Use the exact commands and inspection gates in [PLAN.md](PLAN.md); retain revision, nonzero test listing and outputs in REPORT.md/evidence. Reviewer READY and verifier PASS are prerequisites for acceptance. All dependencies must already be accepted.
