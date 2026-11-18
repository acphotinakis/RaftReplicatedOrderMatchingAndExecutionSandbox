# m06-t03 implementation plan

Status: Proposed. [Contract](TASK.md). Dependencies: m06-t02.

## Baseline evidence

[Observed baseline](../../../BASELINE.md), reviewed 2026-11-18, HEAD 1ddd700 plus working-tree changes. Existing end_to_end test file is a placeholder. No future scenario is already validated. Reinspect files and predecessor reports before starting.

## Architectural assumptions and decisions

experiments.md §5–6. Resolve mandatory ambiguities through the [m00 ADR](../../../m00-contracts/decisions/0001-executable-baseline.md). All economic changes traverse committed commands; integer i64 ticks and integer lots; seeded PRNG; no Tokio/sockets/filesystem/wall clock in pure raft/execution cores. No proposal here silently becomes an accepted decision.

## File changes

- `tests/end_to_end.rs`: existing file to modify; some are empty stubs.
- `scripts/run_cluster.sh`: proposed new file; confirm absence before creation.
- `scripts/run_failover.sh`: proposed new file; confirm absence before creation.
- `results/README.md`: proposed new file; confirm absence before creation.

## Dependency-ordered atomic checklist

- [ ] Confirm predecessor evidence and relevant contract. Condition: experiments.md §5–6 assumptions and required decisions recorded.
- [ ] Implement demonstrate real-process leader failure and recovery in scoped deliverables. Condition: Three nodes converge at common applied indexes; kill after apply-before-reply retries once; follower catch-up, quorum loss, stale leader rejoin, and cold restart preserve declared invariants.
- [ ] Add substantive adverse fixtures to end_to_end. Condition: nonzero listed cases and assertions that detect the named regressions.
- [ ] Execute validation commands below. Condition: exact revision/output and existing-versus-new warnings recorded in REPORT.md.
- [ ] Obtain reviewer READY, resolve findings, and independent verifier PASS. Condition: no pending required exit criterion.

## Exact validation commands

The integration target below is PLANNED, not baseline coverage. The task must create it and list nonzero cases; a zero-match filter is never success.

```bash
export PATH="$HOME/.cargo/bin:$PATH"
cargo fmt --check
cargo check
cargo clippy --all-targets
cargo test --test end_to_end -- --list
cargo test --test end_to_end
```

Loopback/process tests require socket permissions. Record environment blocks without skipping or weakening assertions.

## Residual risks and rollback

Adversarial schedules and incomplete contracts can invalidate apparently correct happy paths. Preserve unrelated working-tree changes. Keep task changes isolated and revert only owned increments if review fails. Do not modify tests to conceal protocol or storage failures.
