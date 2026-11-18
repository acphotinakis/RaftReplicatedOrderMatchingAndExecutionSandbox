# m04-t01 implementation plan

Status: Proposed. [Contract](TASK.md). Dependencies: m02, m03.

## Baseline evidence

[Observed baseline](../../../BASELINE.md), reviewed 2026-11-18, HEAD 1ddd700 plus working-tree changes. No simulator module is exported in src/lib.rs. No future scenario is already validated. Reinspect files and predecessor reports before starting.

## Architectural assumptions and decisions

architecture.md §7–8; experiments.md §7.1. Resolve mandatory ambiguities through the [m00 ADR](../../../m00-contracts/decisions/0001-executable-baseline.md). All economic changes traverse committed commands; integer i64 ticks and integer lots; seeded PRNG; no Tokio/sockets/filesystem/wall clock in pure raft/execution cores. No proposal here silently becomes an accepted decision.

## File changes

- `src/simulator/mod.rs`: proposed new file; confirm absence before creation.
- `src/simulator/network.rs`: proposed new file; confirm absence before creation.
- `src/simulator/storage.rs`: proposed new file; confirm absence before creation.
- `src/lib.rs`: existing file to modify; some are empty stubs.
- `tests/simulator_replay.rs`: proposed new file; confirm absence before creation.

## Dependency-ordered atomic checklist

- [ ] Confirm predecessor evidence and relevant contract. Condition: architecture.md §7–8; experiments.md §7.1 assumptions and required decisions recorded.
- [ ] Implement build seeded simulator and memory adapters in scoped deliverables. Condition: Event priority includes stable tie-break; drops/duplicates/reordering and asymmetric partitions replay identically from seed; memory crash loses unsynced writes only by explicit model.
- [ ] Add substantive adverse fixtures to simulator_replay. Condition: nonzero listed cases and assertions that detect the named regressions.
- [ ] Execute validation commands below. Condition: exact revision/output and existing-versus-new warnings recorded in REPORT.md.
- [ ] Obtain reviewer READY, resolve findings, and independent verifier PASS. Condition: no pending required exit criterion.

## Exact validation commands

The integration target below is PLANNED, not baseline coverage. The task must create it and list nonzero cases; a zero-match filter is never success.

```bash
export PATH="$HOME/.cargo/bin:$PATH"
cargo fmt --check
cargo check
cargo clippy --all-targets
cargo test --test simulator_replay -- --list
cargo test --test simulator_replay
```

Loopback/process tests require socket permissions. Record environment blocks without skipping or weakening assertions.

## Residual risks and rollback

Adversarial schedules and incomplete contracts can invalidate apparently correct happy paths. Preserve unrelated working-tree changes. Keep task changes isolated and revert only owned increments if review fails. Do not modify tests to conceal protocol or storage failures.
