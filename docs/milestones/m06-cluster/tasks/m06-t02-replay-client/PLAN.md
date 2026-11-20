# m06-t02 implementation plan

Status: Proposed. [Contract](TASK.md). Dependencies: m06-t01.

## Baseline evidence

[Observed baseline](../../../BASELINE.md), reviewed 2026-11-18, HEAD 1ddd700 plus working-tree changes. CLI currently supports ingestion and plotting; src/strategy/sma_crossover.rs is empty. No future scenario is already validated. Reinspect files and predecessor reports before starting.

## Architectural assumptions and decisions

execution-model.md §10–11; architecture.md D-16. Resolve mandatory ambiguities through the [m00 ADR](../../../m00-contracts/decisions/0001-executable-baseline.md). All economic changes traverse committed commands; integer i64 ticks and integer lots; seeded PRNG; no Tokio/sockets/filesystem/wall clock in pure raft/execution cores. No proposal here silently becomes an accepted decision. This task is not eligible to start while any decision it depends on remains Proposed or Unresolved in the m00 ADR or the architecture.md §12 decision register.

## File changes

* `src/replay/mod.rs`: owned output; modify if supplied by a predecessor, otherwise create.
* `src/replay/driver.rs`: owned output; modify if supplied by a predecessor, otherwise create.
* `src/common/config.rs`: owned output; modify if supplied by a predecessor, otherwise create.
* `config/market.toml`: owned output; modify if supplied by a predecessor, otherwise create.

* `src/args.rs`: existing file to modify; some are empty stubs.
* `src/cli.rs`: existing file to modify; some are empty stubs.
* `src/client/mod.rs`: prerequisite-created file to modify; supplied by m04-t02.
* `src/strategy/mod.rs`: existing file to modify; some are empty stubs.
* `src/strategy/sma_crossover.rs`: existing file to modify; some are empty stubs.
* `src/lib.rs`: existing file to modify; some are empty stubs.
* `config/strategy.toml`: existing file to modify.
* `tests/replay_cli.rs`: proposed new file; confirm absence before creation.

## Dependency-ordered atomic checklist

* [ ] Confirm predecessor evidence and relevant contract. Condition: execution-model.md §10–11; architecture.md D-16 assumptions and required decisions recorded.
* [ ] Implement expose node/replay/inspect cli and sma driver in scoped deliverables. Condition: Existing ingestion commands continue to work; seeded lockstep replay submits Genesis and normalized events; integer SMA crossover has explicit warmup and future-data isolation.
* [ ] Add substantive adverse fixtures to replay_cli. Condition: nonzero listed cases and assertions that detect the named regressions.
* [ ] Execute validation commands below. Condition: exact revision/output and existing-versus-new warnings recorded in REPORT.md.
* [ ] Obtain reviewer READY, resolve findings, and independent verifier PASS. Condition: no pending required exit criterion.

## Exact validation commands

The integration target below is PLANNED, not baseline coverage. The task must create it and list nonzero cases; a zero-match filter is never success.

```bash
export PATH="/opt/homebrew/bin:$HOME/.cargo/bin:$PATH"
cargo fmt --check
cargo check
cargo clippy --all-targets
test "$(cargo test --test replay_cli -- --list | grep -c ': test$')" -ge 3   # nonzero listed cases; a zero-test target is never success
cargo test --test replay_cli
```

Loopback/process tests require socket permissions. Record environment blocks without skipping or weakening assertions.

## Residual risks and rollback

Adversarial schedules and incomplete contracts can invalidate apparently correct happy paths. Preserve unrelated working-tree changes. Keep task changes isolated and revert only owned increments if review fails. Do not modify tests to conceal protocol or storage failures.

## Cross-task ownership and acceptance checks

Own the cluster submission loop in replay/driver.rs (exported by replay/mod.rs and lib.rs), distinct from m01's pure market/replay iterator. Implement the StrategyCallback frozen in m01-t03; use two client identities, apply-stage waits and original request bytes on retry. Parse market/strategy config via common/config.rs. The driver uses normalized trace payloads, never independent per-replica market input.

Review client/replay first, then CLI/SMA. Exercise no lookahead, warmup, integer SMA overflow and final NoNextBar behavior, stable retry keys, and existing bars/quotes/trades/list/plot CLI regression fixtures. Run existing ingestion tests as well as replay_cli.

Run `cargo test --lib market::` , `cargo test --test market_download` (requires loopback), and `cargo run -- list` in addition to replay_cli. Record a blocked environment honestly; do not replace these with only a new CLI test.
