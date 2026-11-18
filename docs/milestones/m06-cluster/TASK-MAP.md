# m06 task map

## Scope and authority

- Implement production owner loop and bounded transport: architecture.md §7–8; raft-design.md §7, §9.
- Expose node/replay/inspect CLI and SMA driver: execution-model.md §10–11; architecture.md D-16.
- Demonstrate real-process leader failure and recovery: experiments.md §5–6.

## Task decomposition

| ID | Task | State | Dependencies | Outputs |
|---|---|---|---|---|
| [m06-t01](tasks/m06-t01-runtime/TASK.md) | Implement production owner loop and bounded transport | Proposed | m04, m05; D-05 acceptance | src/node/digest_history.rs; src/common/config.rs; src/node/mod.rs; src/transport/mod.rs; src/transport/wire.rs; src/lib.rs; Cargo.toml; config/cluster.toml; tests/runtime_transport.rs |
| [m06-t02](tasks/m06-t02-replay-client/TASK.md) | Expose node/replay/inspect CLI and SMA driver | Proposed | m06-t01 | src/replay/mod.rs; src/replay/driver.rs; src/common/config.rs; config/market.toml; src/args.rs; src/cli.rs; src/client/mod.rs; src/strategy/mod.rs; src/strategy/sma_crossover.rs; src/lib.rs; config/strategy.toml; tests/replay_cli.rs |
| [m06-t03](tasks/m06-t03-process-failover/TASK.md) | Demonstrate real-process leader failure and recovery | Proposed | m06-t02 | tests/end_to_end.rs; scripts/run_cluster.sh; scripts/run_failover.sh |

## Dependency graph and execution phases

```mermaid
flowchart LR
 A["m04, m05"] --> B["m06-t01"] --> C["m06-t02"] --> D["m06-t03"]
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
