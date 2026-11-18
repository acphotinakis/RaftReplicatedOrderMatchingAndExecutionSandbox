# m04 task map

## Scope and authority

- Build seeded simulator and memory adapters: architecture.md §7–8; experiments.md §7.1.
- Wire committed application and retrying clients: execution-model.md §1, §10–11; raft-design.md §8.9.
- Run protocol fault matrix and bounded formal model: experiments.md §5–6; raft-design.md §11–12.

## Task decomposition

| ID | Task | State | Dependencies | Outputs |
|---|---|---|---|---|
| [m04-t01](tasks/m04-t01-scheduler/TASK.md) | Build seeded simulator and memory adapters | Proposed | m02, m03 | src/simulator/observer.rs; Cargo.toml; src/simulator/mod.rs; src/simulator/network.rs; src/simulator/storage.rs; src/lib.rs; tests/simulator_replay.rs |
| [m04-t02](tasks/m04-t02-integration/TASK.md) | Wire committed application and retrying clients | Proposed | m04-t01 | src/simulator/mod.rs; src/simulator/cluster.rs; src/client/mod.rs; src/lib.rs; tests/cluster_simulation.rs |
| [m04-t03](tasks/m04-t03-faults/TASK.md) | Run protocol fault matrix and bounded formal model | Proposed | m04-t02 | tests/simulation_faults.rs; scripts/tla/raft.tla; scripts/tla/raft.cfg; scripts/check_model.sh |

## Dependency graph and execution phases

```mermaid
flowchart LR
 A["m02, m03"] --> B["m04-t01"] --> C["m04-t02"] --> D["m04-t03"]
```

m04-t03 has separately accepted/reviewed simulator and model increments; both are required for its final acceptance.

Confirm predecessors; implement t01 then t02 then t03; review each scoped diff; independently verify before acceptance. Future integration tests must be created by their task, and test listings must contain nonzero relevant cases.

## Risk and invariant matrix

| Requirement | Risk | Evidence |
|---|---|---|
| G1, G2, G4, G5 | Happy-path evidence overstates guarantee | Task-specific adverse scenarios |
| Pure cores | I/O leaks into state transitions | Import inspection and deterministic tests |
| Integer ticks/lots | Rounding or overflow changes economic state | Exact conversion and checked-arithmetic fixtures |
| G4 | Retries duplicate fills | Session outcomes and economic state comparisons |
| G3 | Write confused with sync/commit | Ordered persistence-completion traces on durable adapter |
