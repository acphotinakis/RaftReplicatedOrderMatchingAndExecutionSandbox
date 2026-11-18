# m02-t02: Apply reservations and settlement atomically

- Milestone: m02
- State: Proposed
- Dependencies: m02-t01
- [Task map](../../TASK-MAP.md)

## Goal

Apply reservations and settlement atomically.

## Scope and authority

In scope: execution-model.md §3, §7–8. Out of scope: successor tasks, snapshots, membership changes and unrelated ingestion/plotting rewrites. Planner-only documentation edits do not authorize changes outside the active role.

## Deliverables

- `src/execution/mod.rs`

- `src/execution/portfolio.rs`
- `src/execution/validation.rs`
- `src/execution/state.rs`
- `tests/execution_accounting.rs`

Paths that do not yet exist are proposed output locations, not current implementation evidence.

## Observable exit criteria

Plan-before-mutate rejection leaves economic state unchanged; checked arithmetic and conservation hold after every fill; no negative available balances or overfills.

Guarantee traceability: G2, G4. Use the exact commands and inspection gates in [PLAN.md](PLAN.md); retain revision, nonzero test listing and outputs in REPORT.md/evidence. Reviewer READY and verifier PASS are prerequisites for acceptance. All dependencies must already be accepted.

## Cross-task ownership and acceptance checks

Own `src/execution/state.rs::AppState::apply` as the single composed command application path combining book, reservations, settlement and market reference (`last_trade_px`, `last_trade_qty`, `last_trace_seq`). Trade events update only that reference. Reserve `execution/faults.rs` and `metrics.rs` as unexported empty legacy placeholders; fault injection and sinks are outer-adapter concerns.

Drive the composed apply path to verify plan-before-mutate atomicity on rejection/overflow, conservation, trade reference updates with no fills, and expected pending GTC reservations.
