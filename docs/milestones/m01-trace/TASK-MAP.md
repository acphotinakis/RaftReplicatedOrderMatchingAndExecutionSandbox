# m01 task map

## Scope and authority

- Normalize raw records into exact integer events: experiments.md §2.2; execution-model.md §2.
- Publish immutable traces and verified manifests: experiments.md §2.2, §8.
- Build explicit OHLCV adapter and strategy information boundary: execution-model.md §5.3, §11; limitations.md §4.5.

## Task decomposition

| ID | Task | State | Dependencies | Outputs |
|---|---|---|---|---|
| [m01-t01](tasks/m01-t01-normalize/TASK.md) | Normalize raw records into exact integer events | Proposed | m00 | src/market/normalize.rs; src/market/mod.rs; tests/market_normalization.rs |
| [m01-t02](tasks/m01-t02-manifest/TASK.md) | Publish immutable traces and verified manifests | Proposed | m01-t01 | Cargo.toml; src/market/trace.rs; src/market/mod.rs; tests/trace_manifest.rs |
| [m01-t03](tasks/m01-t03-bar-adapter/TASK.md) | Build explicit OHLCV adapter and strategy information boundary | Proposed | m01-t02 | src/market/bar_adapter.rs; src/market/replay.rs; src/market/mod.rs; tests/bar_adapter.rs |

## Dependency graph and execution phases

```mermaid
flowchart LR
 A["m00"] --> B["m01-t01"] --> C["m01-t02"] --> D["m01-t03"]
```

Confirm predecessors; implement t01 then t02 then t03; review each scoped diff; independently verify before acceptance. Future integration tests must be created by their task, and test listings must contain nonzero relevant cases.

## Risk and invariant matrix

| Requirement | Risk | Evidence |
|---|---|---|
| G2, G4 | Happy-path evidence overstates guarantee | Task-specific adverse scenarios |
| Pure cores | I/O leaks into state transitions | Import inspection and deterministic tests |
| Integer ticks/lots | Rounding or overflow changes economic state | Exact conversion and checked-arithmetic fixtures |
| G4 | Retries duplicate fills | Session outcomes and economic state comparisons |
| G3 | Write confused with sync/commit | Ordered persistence-completion traces on durable adapter |
