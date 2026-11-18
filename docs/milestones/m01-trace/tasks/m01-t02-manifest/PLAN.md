# m01-t02 implementation plan

Status: Proposed. [Contract](TASK.md). Dependencies: m01-t01.

## Baseline evidence

[Observed baseline](../../../BASELINE.md), reviewed 2026-11-18, HEAD 1ddd700 plus working-tree changes. Downloads have exact-query checkpoints but no cryptographic replay manifest. No future scenario is already validated. Reinspect files and predecessor reports before starting.

## Architectural assumptions and decisions

experiments.md §2.2, §8. Resolve mandatory ambiguities through the [m00 ADR](../../../m00-contracts/decisions/0001-executable-baseline.md). All economic changes traverse committed commands; integer i64 ticks and integer lots; seeded PRNG; no Tokio/sockets/filesystem/wall clock in pure raft/execution cores. No proposal here silently becomes an accepted decision.

## File changes

- `src/market/trace.rs`: proposed new file; confirm absence before creation.
- `src/market/mod.rs`: existing file to modify; some are empty stubs.
- `tests/trace_manifest.rs`: proposed new file; confirm absence before creation.

## Dependency-ordered atomic checklist

- [ ] Confirm predecessor evidence and relevant contract. Condition: experiments.md §2.2, §8 assumptions and required decisions recorded.
- [ ] Implement publish immutable traces and verified manifests in scoped deliverables. Condition: Identical normalized inputs produce identical event bytes/hash; changing or truncating a trace fails verification before replay.
- [ ] Add substantive adverse fixtures to trace_manifest. Condition: nonzero listed cases and assertions that detect the named regressions.
- [ ] Execute validation commands below. Condition: exact revision/output and existing-versus-new warnings recorded in REPORT.md.
- [ ] Obtain reviewer READY, resolve findings, and independent verifier PASS. Condition: no pending required exit criterion.

## Exact validation commands

The integration target below is PLANNED, not baseline coverage. The task must create it and list nonzero cases; a zero-match filter is never success.

```bash
export PATH="$HOME/.cargo/bin:$PATH"
cargo fmt --check
cargo check
cargo clippy --all-targets
cargo test --test trace_manifest -- --list
cargo test --test trace_manifest
```

Loopback/process tests require socket permissions. Record environment blocks without skipping or weakening assertions.

## Residual risks and rollback

Adversarial schedules and incomplete contracts can invalidate apparently correct happy paths. Preserve unrelated working-tree changes. Keep task changes isolated and revert only owned increments if review fails. Do not modify tests to conceal protocol or storage failures.
