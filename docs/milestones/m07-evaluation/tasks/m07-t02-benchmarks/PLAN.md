# m07-t02 implementation plan

Status: Proposed. [Contract](TASK.md). Dependencies: m07-t01.

## Baseline evidence

[Observed baseline](../../../BASELINE.md), reviewed 2026-11-18, HEAD 1ddd700 plus working-tree changes. Cargo lacks Criterion/HdrHistogram and benchmark targets. No future scenario is already validated. Reinspect files and predecessor reports before starting.

## Architectural assumptions and decisions

experiments.md §3–4, §7; limitations.md §4.4. Resolve mandatory ambiguities through the [m00 ADR](../../../m00-contracts/decisions/0001-executable-baseline.md). All economic changes traverse committed commands; integer i64 ticks and integer lots; seeded PRNG; no Tokio/sockets/filesystem/wall clock in pure raft/execution cores. No proposal here silently becomes an accepted decision.

## File changes

- `benches/matcher.rs`: proposed new file; confirm absence before creation.
- `benches/cluster.rs`: proposed new file; confirm absence before creation.
- `scripts/run_benchmarks.sh`: proposed new file; confirm absence before creation.
- `Cargo.toml`: existing file to modify; some are empty stubs.
- `tests/benchmark_contract.rs`: proposed new file; confirm absence before creation.
- `results/performance/README.md`: proposed new file; confirm absence before creation.

## Dependency-ordered atomic checklist

- [ ] Confirm predecessor evidence and relevant contract. Condition: experiments.md §3–4, §7; limitations.md §4.4 assumptions and required decisions recorded.
- [ ] Implement measure four controlled baselines and tail latency in scoped deliverables. Condition: B1–B4 share workload and account semantics; open-loop intended-time latency, saturation, repeat counts, CI, CPU/kernel/compiler/flush policy and raw histograms are retained.
- [ ] Add substantive adverse fixtures to benchmark_contract. Condition: nonzero listed cases and assertions that detect the named regressions.
- [ ] Execute validation commands below. Condition: exact revision/output and existing-versus-new warnings recorded in REPORT.md.
- [ ] Obtain reviewer READY, resolve findings, and independent verifier PASS. Condition: no pending required exit criterion.

## Exact validation commands

The integration target below is PLANNED, not baseline coverage. The task must create it and list nonzero cases; a zero-match filter is never success.

```bash
export PATH="$HOME/.cargo/bin:$PATH"
cargo fmt --check
cargo check
cargo clippy --all-targets
cargo test --test benchmark_contract -- --list
cargo test --test benchmark_contract
```

Loopback/process tests require socket permissions. Record environment blocks without skipping or weakening assertions.

## Residual risks and rollback

Machine scheduling, flush policy and client queues confound measurements; retain controls, repeated-run uncertainty and outliers. Preserve unrelated working-tree changes. Keep task changes isolated and revert only owned increments if review fails. Do not modify tests to conceal protocol or storage failures.
