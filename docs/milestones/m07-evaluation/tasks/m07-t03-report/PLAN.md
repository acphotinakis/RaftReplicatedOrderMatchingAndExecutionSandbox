# m07-t03 implementation plan

Status: Proposed. [Contract](TASK.md). Dependencies: m07-t02.

## Baseline evidence

[Observed baseline](../../../BASELINE.md), reviewed 2026-11-18, HEAD 1ddd700 plus working-tree changes. Current specs are design proposals rather than implementation evidence. No future scenario is already validated. Reinspect files and predecessor reports before starting.

## Architectural assumptions and decisions

experiments.md §1, §8; limitations.md §3–4. Resolve mandatory ambiguities through the [m00 ADR](../../../m00-contracts/decisions/0001-executable-baseline.md). All economic changes traverse committed commands; integer i64 ticks and integer lots; seeded PRNG; no Tokio/sockets/filesystem/wall clock in pure raft/execution cores. No proposal here silently becomes an accepted decision.

## File changes

- `docs/report.md`: proposed new file; confirm absence before creation.
- `docs/demo.md`: proposed new file; confirm absence before creation.
- `scripts/verify_artifacts.sh`: proposed new file; confirm absence before creation.
- `results/manifest.json`: proposed new file; confirm absence before creation.
- `tests/artifact_manifest.rs`: proposed new file; confirm absence before creation.

## Dependency-ordered atomic checklist

- [ ] Confirm predecessor evidence and relevant contract. Condition: experiments.md §1, §8; limitations.md §3–4 assumptions and required decisions recorded.
- [ ] Implement deliver scientific report, demo and verified claims in scoped deliverables. Condition: Every G1–G5 claim links to a recorded campaign; failed/unrun scenarios explicit; model bounds and financial realism limits stated; no HFT or exactly-once delivery claim.
- [ ] Add substantive adverse fixtures to artifact_manifest. Condition: nonzero listed cases and assertions that detect the named regressions.
- [ ] Execute validation commands below. Condition: exact revision/output and existing-versus-new warnings recorded in REPORT.md.
- [ ] Obtain reviewer READY, resolve findings, and independent verifier PASS. Condition: no pending required exit criterion.

## Exact validation commands

The integration target below is PLANNED, not baseline coverage. The task must create it and list nonzero cases; a zero-match filter is never success.

```bash
export PATH="$HOME/.cargo/bin:$PATH"
cargo fmt --check
cargo check
cargo clippy --all-targets
cargo test --test artifact_manifest -- --list
cargo test --test artifact_manifest
```

Loopback/process tests require socket permissions. Record environment blocks without skipping or weakening assertions.

## Residual risks and rollback

Adversarial schedules and incomplete contracts can invalidate apparently correct happy paths. Preserve unrelated working-tree changes. Keep task changes isolated and revert only owned increments if review fails. Do not modify tests to conceal protocol or storage failures.
