# m07-t02: Measure four controlled baselines and tail latency

- Milestone: m07
- State: Proposed
- Dependencies: m07-t01
- [Task map](../../TASK-MAP.md)

## Goal

Measure four controlled baselines and tail latency.

## Scope and authority

In scope: experiments.md §3–4, §7; limitations.md §4.4. Out of scope: successor tasks, snapshots, membership changes and unrelated ingestion/plotting rewrites. Planner-only documentation edits do not authorize changes outside the active role.

## Deliverables

- `scripts/bench/matcher.rs`
- `scripts/bench/cluster.rs`
- `scripts/run_benchmarks.sh`
- `Cargo.toml`
- `tests/benchmark_contract.rs`

Paths that do not yet exist are proposed output locations, not current implementation evidence. The script must require an explicit `--output` directory. The verifier owns the `evidence/performance/` directory and records all benchmark evidence there; the implementer authors no evidence files and no checked-in evidence README.

## Required execution evidence

Run the campaign/measurement/artifact-verification script specified in PLAN.md. Nonempty machine-readable outputs must cover every claimed scenario or B1–B4 baseline; an unrun/missing case is BLOCKED, a failed assertion is FAIL. Contract tests alone cannot satisfy measurement or campaign claims. All evidence stays in this task package.

## Observable exit criteria

B1–B4 share workload and account semantics; open-loop intended-time latency, saturation, repeat counts, CI, CPU/kernel/compiler/flush policy and raw histograms are retained.

Guarantee traceability: G1, G2, G3, G4, G5. Use the exact commands and inspection gates in [PLAN.md](PLAN.md); retain revision, nonzero test listing and outputs in REPORT.md/evidence. Reviewer READY and verifier PASS are prerequisites for acceptance. All dependencies must already be accepted.

## Cross-task ownership and acceptance checks

Own all four benchmark harnesses and benchmark adapter assembly. B1 drives composed apply only; B2 drives the same apply+WAL adapter without consensus; B3 uses m06's memory-only cluster mode with transport; B4 uses its durable mode. Reuse m05 synchronization/WAL and m06 runtime mode, not a second Raft/matcher implementation. Review each baseline separately before comparison.

benchmark_contract verifies workload/account equality and actual mode selection, excludes sync from B3 and requires it for B2/B4, records intended-arrival queueing, and rejects absent platform controls/provenance. Linux hardware counters require actual supported-host evidence, not fabricated zeros.
