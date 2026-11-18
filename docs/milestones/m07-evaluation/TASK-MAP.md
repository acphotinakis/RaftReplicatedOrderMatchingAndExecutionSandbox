# m07 task map

## Scope and authority

- Package reproducible correctness campaign: experiments.md F01–F16, §6–8; limitations.md §3.
- Measure four controlled baselines and tail latency: experiments.md §3–4, §7; limitations.md §4.4.
- Deliver scientific report, demo and verified claims: experiments.md §1, §8; limitations.md §3–4.

## Task decomposition

| ID | Task | State | Dependencies | Outputs |
|---|---|---|---|---|
| [m07-t01](tasks/m07-t01-campaign/TASK.md) | Package reproducible correctness campaign | Proposed | m06 | tests/fixtures/digest_history/; scripts/check_digest_history.rs; Cargo.toml; scripts/run_fault_campaign.sh; tests/fault_campaign.rs |
| [m07-t02](tasks/m07-t02-benchmarks/TASK.md) | Measure four controlled baselines and tail latency | Proposed | m07-t01 | scripts/bench/matcher.rs; scripts/bench/cluster.rs; scripts/run_benchmarks.sh; Cargo.toml; tests/benchmark_contract.rs |
| [m07-t03](tasks/m07-t03-report/TASK.md) | Deliver scientific report, demo and verified claims | Proposed | m07-t02 | scripts/verify_artifacts.sh; tests/artifact_manifest.rs; docs/report.md; docs/demo.md |

## Dependency graph and execution phases

```mermaid
flowchart LR
 A["m06"] --> B["m07-t01"] --> C["m07-t02"] --> D["m07-t03"]
```

Confirm predecessors; implement t01 then t02 then t03; review each scoped diff; independently verify before acceptance. Future integration tests must be created by their task, and test listings must contain nonzero relevant cases.

## Risk and invariant matrix

| Requirement | Risk | Evidence |
|---|---|---|
| G1, G2, G3, G4, G5 | Happy-path evidence overstates guarantee | Task-specific adverse scenarios |
| Pure cores | I/O leaks into state transitions | Import inspection and deterministic tests |
| Integer ticks/lots | Rounding or overflow changes economic state | Exact conversion and checked-arithmetic fixtures |
| G4 | Retries duplicate fills | Session outcomes and economic state comparisons |
| G3 | Write confused with sync/commit | Ordered persistence-completion traces on durable adapter |
