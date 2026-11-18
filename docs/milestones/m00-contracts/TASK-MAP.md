# m00 task map

## Scope and authority

- Resolve executable specification decisions: docs/specs/architecture.md §12; execution-model.md §2, §5.3; raft-design.md §9–10.
- Define shared command and outcome contracts: execution-model.md §2–4, §9.
- Define pure Raft inputs, effects, and completion protocol: raft-design.md §4–7, §9.

## Task decomposition

| ID | Task | State | Dependencies | Outputs |
|---|---|---|---|---|
| [m00-t01](tasks/m00-t01-decisions/TASK.md) | Resolve executable specification decisions | Proposed | None | docs/milestones/m00-contracts/decisions/0001-executable-baseline.md |
| [m00-t02](tasks/m00-t02-domain/TASK.md) | Define shared command and outcome contracts | Proposed | m00-t01 | src/common/mod.rs; src/common/types.rs; src/execution/mod.rs; src/execution/command.rs; src/lib.rs; Cargo.toml |
| [m00-t03](tasks/m00-t03-effects/TASK.md) | Define pure Raft inputs, effects, and completion protocol | Proposed | m00-t02 | src/raft/mod.rs; src/raft/core.rs; src/raft/rpc.rs; src/lib.rs |

## Dependency graph and execution phases

```mermaid
flowchart LR
 A["Baseline"] --> B["m00-t01"] --> C["m00-t02"] --> D["m00-t03"]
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
