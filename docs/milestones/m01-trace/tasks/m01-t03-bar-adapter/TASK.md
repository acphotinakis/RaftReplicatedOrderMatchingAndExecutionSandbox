# m01-t03: Build explicit OHLCV adapter and strategy information boundary

- Milestone: m01
- State: Proposed
- Dependencies: m01-t02
- [Task map](../../TASK-MAP.md)

## Goal

Build explicit OHLCV adapter and strategy information boundary.

## Scope and authority

In scope: execution-model.md §5.3, §11; limitations.md §4.5. Out of scope: successor tasks, snapshots, membership changes and unrelated ingestion/plotting rewrites. Planner-only documentation edits do not authorize changes outside the active role.

## Deliverables

- `src/market/bar_adapter.rs`
- `src/market/replay.rs`
- `src/market/mod.rs`
- `tests/bar_adapter.rs`

Paths that do not yet exist are proposed output locations, not current implementation evidence.

## Observable exit criteria

Opening quote then liquidity-clear ordering is fixed; spread/size/collar parameters are recorded; future open never reaches strategy decision callback.

Guarantee traceability: G2, G4. Use the exact commands and inspection gates in [PLAN.md](PLAN.md); retain revision, nonzero test listing and outputs in REPORT.md/evidence. Reviewer READY and verifier PASS are prerequisites for acceptance. All dependencies must already be accepted.
