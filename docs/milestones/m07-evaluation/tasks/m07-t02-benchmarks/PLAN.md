# m07-t02 implementation plan

Status: Proposed. [Contract](TASK.md). Dependencies: m07-t01.

## Baseline evidence

[Observed baseline](../../../BASELINE.md), reviewed 2026-11-18, HEAD 1ddd700 plus working-tree changes. Cargo lacks Criterion/HdrHistogram and benchmark targets. No future scenario is already validated. Reinspect files and predecessor reports before starting.

## Architectural assumptions and decisions

experiments.md §3–4, §7; limitations.md §4.4. Resolve mandatory ambiguities through the [m00 ADR](../../../m00-contracts/decisions/0001-executable-baseline.md). All economic changes traverse committed commands; integer i64 ticks and integer lots; seeded PRNG; no Tokio/sockets/filesystem/wall clock in pure raft/execution cores. No proposal here silently becomes an accepted decision. This task is not eligible to start while any decision it depends on remains Proposed or Unresolved in the m00 ADR or the architecture.md §12 decision register.

## File changes

* `scripts/bench/matcher.rs`: proposed new file; confirm absence before creation.
* `scripts/bench/cluster.rs`: proposed new file; confirm absence before creation.
* `scripts/run_benchmarks.sh`: proposed new file; confirm absence before creation.
* `Cargo.toml`: existing file to modify; some are empty stubs.
* `tests/benchmark_contract.rs`: proposed new file; confirm absence before creation.

The verifier owns `evidence/performance/` under this task package and records benchmark output there. The implementer authors no evidence path; the script must require an explicit `--output` argument that points at a verifier-owned directory.

Register explicit Cargo `[[bench]]` targets with `path = "scripts/bench/matcher.rs"` and `path = "scripts/bench/cluster.rs"` ; no top-level benches edits are authorized. Benchmark evidence stays in this task's evidence/performance directory.

## Dependency-ordered atomic checklist

* [ ] Confirm predecessor evidence and relevant contract. Condition: experiments.md §3–4, §7; limitations.md §4.4 assumptions and required decisions recorded.
* [ ] Implement measure four controlled baselines and tail latency in scoped deliverables. Condition: B1–B4 share workload and account semantics; open-loop intended-time latency, saturation, repeat counts, CI, CPU/kernel/compiler/flush policy and raw histograms are retained.
* [ ] Add substantive adverse fixtures to benchmark_contract. Condition: nonzero listed cases and assertions that detect the named regressions.
* [ ] Execute validation commands below. Condition: exact revision/output and existing-versus-new warnings recorded in REPORT.md.
* [ ] Obtain reviewer READY, resolve findings, and independent verifier PASS. Condition: no pending required exit criterion.

## Exact validation commands

The integration target below is PLANNED, not baseline coverage. The task must create it and list nonzero cases; a zero-match filter is never success.

```bash
export PATH="/opt/homebrew/bin:$HOME/.cargo/bin:$PATH"
cargo fmt --check
cargo check
cargo clippy --all-targets
test "$(cargo test --test benchmark_contract -- --list | grep -c ': test$')" -ge 3   # nonzero listed cases; a zero-test target is never success
cargo test --test benchmark_contract
bash scripts/run_benchmarks.sh --output docs/milestones/m07-evaluation/tasks/m07-t02-benchmarks/evidence/performance
```

Loopback/process tests require socket permissions. Record environment blocks without skipping or weakening assertions.

The script invocation above is a required proposed CLI contract to implement in this task. A successful integration test alone is insufficient. Exit nonzero for missing, empty, malformed, or incomplete scenario/baseline evidence; retain the exact revision, seed, workload, platform, durability policy and command output.

## Residual risks and rollback

Machine scheduling, flush policy and client queues confound measurements; retain controls, repeated-run uncertainty and outliers. Preserve unrelated working-tree changes. Keep task changes isolated and revert only owned increments if review fails. Do not modify tests to conceal protocol or storage failures.

## Cross-task ownership and acceptance checks

Own all four benchmark harnesses and benchmark adapter assembly. B1 drives composed apply only; B2 drives the same apply+WAL adapter without consensus; B3 uses m06's memory-only cluster mode with transport; B4 uses its durable mode. Reuse m05 synchronization/WAL and m06 runtime mode, not a second Raft/matcher implementation. Review each baseline separately before comparison.

benchmark_contract verifies workload/account equality and actual mode selection, excludes sync from B3 and requires it for B2/B4, records intended-arrival queueing, and rejects absent platform controls/provenance. Linux hardware counters require actual supported-host evidence, not fabricated zeros.
