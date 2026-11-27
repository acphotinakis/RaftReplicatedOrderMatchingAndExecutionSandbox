# m04-t01 implementation plan

Status: Proposed. [Contract](TASK.md). Dependencies: m02, m03.

## Baseline evidence

[Observed baseline](../../../BASELINE.md), reviewed 2026-11-18, HEAD 1ddd700 plus working-tree changes. No simulator module is exported in src/lib.rs. No future scenario is already validated. Reinspect files and predecessor reports before starting.

## Architectural assumptions and decisions

architecture.md §7–8; experiments.md §7.1. Resolve mandatory ambiguities through the [m00 ADR](../../../m00-contracts/decisions/0001-executable-baseline.md). All economic changes traverse committed commands; integer i64 ticks and integer lots; seeded PRNG; no Tokio/sockets/filesystem/wall clock in pure raft/execution cores. No proposal here silently becomes an accepted decision. This task is not eligible to start while any decision it depends on remains Proposed or Unresolved in the m00 ADR or the architecture.md §12 decision register.

## File changes

* `src/simulator/observer.rs`: owned output; modify if supplied by a predecessor, otherwise create.
* `Cargo.toml`: owned output; modify if supplied by a predecessor, otherwise create.

* `src/simulator/mod.rs`: proposed new file; confirm absence before creation.
* `src/simulator/network.rs`: proposed new file; confirm absence before creation.
* `src/simulator/storage.rs`: proposed new file; confirm absence before creation.
* `src/lib.rs`: existing file to modify; some are empty stubs.
* `tests/simulator_replay.rs`: proposed new file; confirm absence before creation.

## Dependency-ordered atomic checklist

* [x] Confirm predecessor evidence and relevant contract. Condition: architecture.md §7–8; experiments.md §7.1 assumptions and required decisions recorded.
* [x] Implement build seeded simulator and memory adapters in scoped deliverables. Condition: Event priority includes stable tie-break; drops/duplicates/reordering and asymmetric partitions replay identically from seed; memory crash loses unsynced writes only by explicit model.
* [x] Add substantive adverse fixtures to simulator_replay. Condition: nonzero listed cases and assertions that detect the named regressions.
* [x] Execute validation commands below. Condition: exact revision/output and existing-versus-new warnings recorded in REPORT.md.
* [x] Obtain reviewer READY, resolve findings, and independent verifier PASS. Condition: no pending required exit criterion.

## Exact validation commands

The integration target below is PLANNED, not baseline coverage. The task must create it and list nonzero cases; a zero-match filter is never success.

```bash
export PATH="/opt/homebrew/bin:$HOME/.cargo/bin:$PATH"
cargo fmt --check
cargo check
cargo clippy --all-targets
test "$(cargo test --test simulator_replay -- --list | grep -c ': test$')" -ge 4   # nonzero listed cases; a zero-test target is never success
cargo test --test simulator_replay
```

Loopback/process tests require socket permissions. Record environment blocks without skipping or weakening assertions.

## Residual risks and rollback

Adversarial schedules and incomplete contracts can invalidate apparently correct happy paths. Preserve unrelated working-tree changes. Keep task changes isolated and revert only owned increments if review fails. Do not modify tests to conceal protocol or storage failures.

## Cross-task ownership and acceptance checks

Own the global invariant observer in `simulator/observer.rs` , consuming the shared pure `DigestRecord` defined by m00-t02 in common/types.rs, with index, term, node/incarnation and canonical component/log/state digests. Retain per-applied-index histories, and compare every shared applied index across nodes; gaps and conflicting prefixes fail. The observer checks R1–R11 and A1–A8 where the relevant state exists: election uniqueness, monotonic terms/indices, pairwise log matching, leader-completeness ledger and economic invariants. No filesystem sink enters pure cores. Reuse the PRNG frozen by m00-t03/m03-t01; Cargo.toml changes are allowed only for the simulator's explicitly needed dependency/features.

Inject intentional log/state mismatches, missing digest indexes, same-index/different-term, seed replay and stable event ties. The modeled storage follows architecture §8.3 and ADR WAL assumptions: synchronized bytes survive modeled crash, unsynced bytes may survive or be lost, corruption is a separately labeled fault; no simulation establishes physical G3.
