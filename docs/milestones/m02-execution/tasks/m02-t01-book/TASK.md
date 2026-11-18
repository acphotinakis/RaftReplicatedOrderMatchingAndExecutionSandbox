# m02-t01: Implement limit-order book and quote liquidity

- Milestone: m02
- State: Proposed
- Dependencies: m00, m01
- [Task map](../../TASK-MAP.md)

## Goal

Implement limit-order book and quote liquidity.

## Scope and authority

In scope: execution-model.md §5–6. Out of scope: successor tasks, snapshots, membership changes and unrelated ingestion/plotting rewrites. Planner-only documentation edits do not authorize changes outside the active role.

## Deliverables

- `src/execution/book.rs`
- `src/execution/mod.rs`
- `tests/execution_matching.rs`

Paths that do not yet exist are proposed output locations, not current implementation evidence.

## Observable exit criteria

Price-time priority, partial fills, quote expiry, bid-before-ask processing and resting remainders match golden traces; trades update reference only.

Guarantee traceability: G2, G4. Use the exact commands and inspection gates in [PLAN.md](PLAN.md); retain revision, nonzero test listing and outputs in REPORT.md/evidence. Reviewer READY and verifier PASS are prerequisites for acceptance. All dependencies must already be accepted.
