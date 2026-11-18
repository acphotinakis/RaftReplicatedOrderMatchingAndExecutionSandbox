# m00-t03 implementation plan

Status: Proposed. [Contract](TASK.md). Dependencies: m00-t02.

## Baseline evidence

[Observed baseline](../../../BASELINE.md), reviewed 2026-11-18, HEAD 1ddd700 plus working-tree changes. src/raft/*.rs are empty; no runtime drivers exist. No future scenario is already validated. Reinspect files and predecessor reports before starting.

## Architectural assumptions and decisions

raft-design.md §4–7, §9. Resolve mandatory ambiguities through the [m00 ADR](../../../m00-contracts/decisions/0001-executable-baseline.md). All economic changes traverse committed commands; integer i64 ticks and integer lots; seeded PRNG; no Tokio/sockets/filesystem/wall clock in pure raft/execution cores. No proposal here silently becomes an accepted decision.

## File changes

- `src/raft/mod.rs`: existing file to modify; some are empty stubs.
- `src/raft/core.rs`: new file to create; absent at reviewed baseline.
- `src/raft/rpc.rs`: existing file to modify; some are empty stubs.
- `src/lib.rs`: existing file to modify; some are empty stubs.

## Dependency-ordered atomic checklist

- [ ] Confirm predecessor evidence and relevant contract. Condition: raft-design.md §4–7, §9 assumptions and required decisions recorded.
- [ ] Implement define pure raft inputs, effects, and completion protocol in scoped deliverables. Condition: Pure step interface exposes persistence tokens and applied acknowledgments; test proves dependent sends cannot escape before completion.
- [ ] Add substantive adverse fixtures to raft_contracts. Condition: nonzero listed cases and assertions that detect the named regressions.
- [ ] Execute validation commands below. Condition: exact revision/output and existing-versus-new warnings recorded in REPORT.md.
- [ ] Obtain reviewer READY, resolve findings, and independent verifier PASS. Condition: no pending required exit criterion.

## Exact validation commands

The integration target below is PLANNED, not baseline coverage. The task must create it and list nonzero cases; a zero-match filter is never success.

```bash
export PATH="$HOME/.cargo/bin:$PATH"
cargo fmt --check
cargo check
cargo clippy --all-targets
cargo test --test raft_contracts -- --list
cargo test --test raft_contracts
```

Loopback/process tests require socket permissions. Record environment blocks without skipping or weakening assertions.

## Residual risks and rollback

Adversarial schedules and incomplete contracts can invalidate apparently correct happy paths. Preserve unrelated working-tree changes. Keep task changes isolated and revert only owned increments if review fails. Do not modify tests to conceal protocol or storage failures.
