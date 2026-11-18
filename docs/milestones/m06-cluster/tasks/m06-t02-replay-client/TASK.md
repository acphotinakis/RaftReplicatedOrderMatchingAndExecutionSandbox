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

- `src/replay/mod.rs`
- `src/replay/driver.rs`
- `src/common/config.rs`
- `config/market.toml`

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

## Cross-task ownership and acceptance checks

Own the cluster submission loop in replay/driver.rs (exported by replay/mod.rs and lib.rs), distinct from m01's pure market/replay iterator. Implement the StrategyCallback frozen in m01-t03; use two client identities, apply-stage waits and original request bytes on retry. Parse market/strategy config via common/config.rs. The driver uses normalized trace payloads, never independent per-replica market input.

Review client/replay first, then CLI/SMA. Exercise no lookahead, warmup, integer SMA overflow and final NoNextBar behavior, stable retry keys, and existing bars/quotes/trades/list/plot CLI regression fixtures. Run existing ingestion tests as well as replay_cli.
