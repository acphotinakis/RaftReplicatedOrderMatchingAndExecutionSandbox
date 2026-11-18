# m06-t02: Expose node/replay/inspect CLI and SMA driver

- Milestone: m06
- State: Proposed
- Dependencies: m06-t01
- [Task map](../../TASK-MAP.md)

## Goal

Expose node/replay/inspect CLI and SMA driver.

## Scope and authority

In scope: execution-model.md §10–11; architecture.md D-16. Out of scope: successor tasks, snapshots, membership changes and unrelated ingestion/plotting rewrites. Planner-only documentation edits do not authorize changes outside the active role.

## Deliverables

- `src/args.rs`
- `src/cli.rs`
- `src/client/mod.rs`
- `src/strategy/mod.rs`
- `src/strategy/sma_crossover.rs`
- `src/lib.rs`
- `config/strategy.toml`
- `tests/replay_cli.rs`

Paths that do not yet exist are proposed output locations, not current implementation evidence.

## Observable exit criteria

Existing ingestion commands continue to work; seeded lockstep replay submits Genesis and normalized events; integer SMA crossover has explicit warmup and future-data isolation.

Guarantee traceability: G1, G2, G3, G4, G5. Use the exact commands and inspection gates in [PLAN.md](PLAN.md); retain revision, nonzero test listing and outputs in REPORT.md/evidence. Reviewer READY and verifier PASS are prerequisites for acceptance. All dependencies must already be accepted.
