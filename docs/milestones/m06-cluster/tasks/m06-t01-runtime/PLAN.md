# m06-t01 implementation plan

Status: Proposed. [Contract](TASK.md). Dependencies: m04, m05.

## Baseline evidence

[Observed baseline](../../../BASELINE.md), reviewed 2026-11-18, HEAD 1ddd700 plus working-tree changes. Tokio/Reqwest exist for ingestion; no node process, peer transport, or protocol schema exists. No future scenario is already validated. Reinspect files and predecessor reports before starting.

## Architectural assumptions and decisions

architecture.md §7–8; raft-design.md §7, §9. Resolve mandatory ambiguities through the [m00 ADR](../../../m00-contracts/decisions/0001-executable-baseline.md). All economic changes traverse committed commands; integer i64 ticks and integer lots; seeded PRNG; no Tokio/sockets/filesystem/wall clock in pure raft/execution cores. No proposal here silently becomes an accepted decision.

## File changes

- `src/node/mod.rs`: proposed new file; confirm absence before creation.
- `src/transport/mod.rs`: proposed new file; confirm absence before creation.
- `src/transport/rpc.rs`: proposed new file; confirm absence before creation.
- `src/lib.rs`: existing file to modify; some are empty stubs.
- `proto/raft.proto`: proposed new file; confirm absence before creation.
- `build.rs`: proposed new file; confirm absence before creation.
- `Cargo.toml`: existing file to modify; some are empty stubs.
- `config/cluster.toml`: proposed new file; confirm absence before creation.
- `tests/runtime_transport.rs`: proposed new file; confirm absence before creation.

## Dependency-ordered atomic checklist

- [ ] Confirm predecessor evidence and relevant contract. Condition: architecture.md §7–8; raft-design.md §7, §9 assumptions and required decisions recorded.
- [ ] Implement production owner loop and bounded transport in scoped deliverables. Condition: Single owner serializes node state; bounded frames/queues and peer identity validation hold; driver persists before dependent sends and applies; no I/O enters pure cores.
- [ ] Add substantive adverse fixtures to runtime_transport. Condition: nonzero listed cases and assertions that detect the named regressions.
- [ ] Execute validation commands below. Condition: exact revision/output and existing-versus-new warnings recorded in REPORT.md.
- [ ] Obtain reviewer READY, resolve findings, and independent verifier PASS. Condition: no pending required exit criterion.

## Exact validation commands

The integration target below is PLANNED, not baseline coverage. The task must create it and list nonzero cases; a zero-match filter is never success.

```bash
export PATH="$HOME/.cargo/bin:$PATH"
cargo fmt --check
cargo check
cargo clippy --all-targets
cargo test --test runtime_transport -- --list
cargo test --test runtime_transport
```

Loopback/process tests require socket permissions. Record environment blocks without skipping or weakening assertions.

## Residual risks and rollback

Adversarial schedules and incomplete contracts can invalidate apparently correct happy paths. Preserve unrelated working-tree changes. Keep task changes isolated and revert only owned increments if review fails. Do not modify tests to conceal protocol or storage failures.
