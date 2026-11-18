# m04-t03 implementation plan

Status: Proposed. [Contract](TASK.md). Dependencies: m04-t02.

## Baseline evidence

[Observed baseline](../../../BASELINE.md), reviewed 2026-11-18, HEAD 1ddd700 plus working-tree changes. TLA+/TLC artifacts and simulated fault tests are absent. No future scenario is already validated. Reinspect files and predecessor reports before starting.

## Architectural assumptions and decisions

experiments.md §5–6; raft-design.md §11–12. Resolve mandatory ambiguities through the [m00 ADR](../../../m00-contracts/decisions/0001-executable-baseline.md). All economic changes traverse committed commands; integer i64 ticks and integer lots; seeded PRNG; no Tokio/sockets/filesystem/wall clock in pure raft/execution cores. No proposal here silently becomes an accepted decision.

## File changes

- `tests/simulation_faults.rs`: proposed new file; confirm absence before creation.
- `scripts/tla/raft.tla`: proposed new file; confirm absence before creation.
- `scripts/tla/raft.cfg`: proposed new file; confirm absence before creation.
- `scripts/check_model.sh`: proposed new file; confirm absence before creation.
- `Cargo.toml`: existing file to modify; some are empty stubs.

## Dependency-ordered atomic checklist

- [ ] Confirm predecessor evidence and relevant contract. Condition: experiments.md §5–6; raft-design.md §11–12 assumptions and required decisions recorded.
- [ ] Implement run protocol fault matrix and bounded formal model in scoped deliverables. Condition: F01,F02,F05–F10,F12,F14 pass under simulated storage assumptions; every failure records seed/history; bounded model checks declared invariants with retained TLC output.
- [ ] Add substantive adverse fixtures to simulation_faults. Condition: nonzero listed cases and assertions that detect the named regressions.
- [ ] Execute validation commands below. Condition: exact revision/output and existing-versus-new warnings recorded in REPORT.md.
- [ ] Obtain reviewer READY, resolve findings, and independent verifier PASS. Condition: no pending required exit criterion.

## Exact validation commands

The integration target below is PLANNED, not baseline coverage. The task must create it and list nonzero cases; a zero-match filter is never success.

```bash
export PATH="$HOME/.cargo/bin:$PATH"
cargo fmt --check
cargo check
cargo clippy --all-targets
cargo test --test simulation_faults -- --list
cargo test --test simulation_faults
bash scripts/check_model.sh
```

The planned check_model.sh must invoke TLC against scripts/tla/raft.tla and raft.cfg with pinned tool provenance, exit nonzero on invariant violations, and retain state counts, bounds and full output in task evidence. Loopback/process tests require socket permissions. Record missing TLC/Java or environment blocks without skipping or weakening assertions.

## Residual risks and rollback

Adversarial schedules and incomplete contracts can invalidate apparently correct happy paths. Preserve unrelated working-tree changes. Keep task changes isolated and revert only owned increments if review fails. Do not modify tests to conceal protocol or storage failures.
