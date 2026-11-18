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

## Cross-task ownership and acceptance checks

Parse original JSON decimal tokens or decimal text with checked integer scaling; never normalize from f64 DTOs or round binary floats. Price 470.9605 must map to 4709605 ticks; 9007199.2547 must map exactly to 90071992547; 471.001212 must reject as unrepresentable. Preserve source token precision and reject invalid/nonfinite/overflow quantities and times.

The normalization target must include these adversarial decimal fixtures, integer overflow, malformed timestamps and stable tie ordering.
