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

- `benches/matcher.rs`
- `benches/cluster.rs`
- `scripts/run_benchmarks.sh`
- `Cargo.toml`
- `tests/benchmark_contract.rs`
- `results/performance/README.md`

Paths that do not yet exist are proposed output locations, not current implementation evidence.

## Observable exit criteria

B1–B4 share workload and account semantics; open-loop intended-time latency, saturation, repeat counts, CI, CPU/kernel/compiler/flush policy and raw histograms are retained.

Guarantee traceability: G1, G2, G3, G4, G5. Use the exact commands and inspection gates in [PLAN.md](PLAN.md); retain revision, nonzero test listing and outputs in REPORT.md/evidence. Reviewer READY and verifier PASS are prerequisites for acceptance. All dependencies must already be accepted.
