# m00-t02 implementation plan

Status: Proposed. [Contract](TASK.md). Dependencies: m00-t01.

## Baseline evidence

[Observed baseline](../../../BASELINE.md), reviewed 2026-11-18, HEAD 1ddd700 plus working-tree changes. src/common/*.rs and src/execution/command.rs are empty. No future scenario is already validated. Reinspect files and predecessor reports before starting.

## Architectural assumptions and decisions

execution-model.md §2–4, §9. Resolve mandatory ambiguities through the [m00 ADR](../../../m00-contracts/decisions/0001-executable-baseline.md). All economic changes traverse committed commands; integer i64 ticks and integer lots; seeded PRNG; no Tokio/sockets/filesystem/wall clock in pure raft/execution cores. No proposal here silently becomes an accepted decision.

## File changes

- `src/common/mod.rs`: existing file to modify; some are empty stubs.
- `src/common/types.rs`: proposed new file; confirm absence before creation.
- `src/execution/mod.rs`: existing file to modify; some are empty stubs.
- `src/execution/command.rs`: existing file to modify; some are empty stubs.
- `src/lib.rs`: existing file to modify; some are empty stubs.
- `Cargo.toml`: existing file to modify; some are empty stubs.

## Dependency-ordered atomic checklist

- [ ] Confirm predecessor evidence and relevant contract. Condition: execution-model.md §2–4, §9 assumptions and required decisions recorded.
- [ ] Implement define shared command and outcome contracts in scoped deliverables. Condition: Newtypes reject invalid tick/lot bounds; versioned envelope round-trips canonically; same key with different payload has a defined outcome.
- [ ] Add substantive adverse fixtures to contracts. Condition: nonzero listed cases and assertions that detect the named regressions.
- [ ] Execute validation commands below. Condition: exact revision/output and existing-versus-new warnings recorded in REPORT.md.
- [ ] Obtain reviewer READY, resolve findings, and independent verifier PASS. Condition: no pending required exit criterion.

## Exact validation commands

The integration target below is PLANNED, not baseline coverage. The task must create it and list nonzero cases; a zero-match filter is never success.

```bash
export PATH="$HOME/.cargo/bin:$PATH"
cargo fmt --check
cargo check
cargo clippy --all-targets
cargo test --test contracts -- --list
cargo test --test contracts
```

Loopback/process tests require socket permissions. Record environment blocks without skipping or weakening assertions.

## Residual risks and rollback

Adversarial schedules and incomplete contracts can invalidate apparently correct happy paths. Preserve unrelated working-tree changes. Keep task changes isolated and revert only owned increments if review fails. Do not modify tests to conceal protocol or storage failures.
