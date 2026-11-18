# m02-t02 implementation plan

Status: Proposed. [Contract](TASK.md). Dependencies: m02-t01.

## Baseline evidence

[Observed baseline](../../../BASELINE.md), reviewed 2026-11-18, HEAD 1ddd700 plus working-tree changes. No replicated account state or reservation implementation exists. No future scenario is already validated. Reinspect files and predecessor reports before starting.

## Architectural assumptions and decisions

execution-model.md §3, §7–8. Resolve mandatory ambiguities through the [m00 ADR](../../../m00-contracts/decisions/0001-executable-baseline.md). All economic changes traverse committed commands; integer i64 ticks and integer lots; seeded PRNG; no Tokio/sockets/filesystem/wall clock in pure raft/execution cores. No proposal here silently becomes an accepted decision.

## File changes

- `src/execution/portfolio.rs`: new file to create; absent at reviewed baseline.
- `src/execution/validation.rs`: existing file to modify; some are empty stubs.
- `src/execution/state.rs`: new file to create; absent at reviewed baseline.
- `tests/execution_accounting.rs`: proposed new file; confirm absence before creation.

## Dependency-ordered atomic checklist

- [ ] Confirm predecessor evidence and relevant contract. Condition: execution-model.md §3, §7–8 assumptions and required decisions recorded.
- [ ] Implement apply reservations and settlement atomically in scoped deliverables. Condition: Plan-before-mutate rejection leaves economic state unchanged; checked arithmetic and conservation hold after every fill; no negative available balances or overfills.
- [ ] Add substantive adverse fixtures to execution_accounting. Condition: nonzero listed cases and assertions that detect the named regressions.
- [ ] Execute validation commands below. Condition: exact revision/output and existing-versus-new warnings recorded in REPORT.md.
- [ ] Obtain reviewer READY, resolve findings, and independent verifier PASS. Condition: no pending required exit criterion.

## Exact validation commands

The integration target below is PLANNED, not baseline coverage. The task must create it and list nonzero cases; a zero-match filter is never success.

```bash
export PATH="$HOME/.cargo/bin:$PATH"
cargo fmt --check
cargo check
cargo clippy --all-targets
cargo test --test execution_accounting -- --list
cargo test --test execution_accounting
```

Loopback/process tests require socket permissions. Record environment blocks without skipping or weakening assertions.

## Residual risks and rollback

Adversarial schedules and incomplete contracts can invalidate apparently correct happy paths. Preserve unrelated working-tree changes. Keep task changes isolated and revert only owned increments if review fails. Do not modify tests to conceal protocol or storage failures.
