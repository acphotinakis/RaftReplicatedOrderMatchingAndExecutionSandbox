# m02 task map

## Scope and authority

- Implement limit-order book and quote liquidity: execution-model.md §5–6.
- Apply reservations and settlement atomically: execution-model.md §3, §7–8.
- Add replicated sessions and canonical state digests: execution-model.md §4, §9–10.

## Task decomposition

| ID | Task | State | Dependencies | Outputs |
|---|---|---|---|---|
| [m02-t01](tasks/m02-t01-book/TASK.md) | Implement limit-order book and quote liquidity | Proposed | m00, m01 | tests/fixtures/golden/matching.json; src/execution/book.rs; src/execution/mod.rs; tests/execution_matching.rs |
| [m02-t02](tasks/m02-t02-accounting/TASK.md) | Apply reservations and settlement atomically | Proposed | m02-t01 | src/execution/mod.rs; src/execution/portfolio.rs; src/execution/validation.rs; src/execution/state.rs; tests/execution_accounting.rs |
| [m02-t03](tasks/m02-t03-sessions-digests/TASK.md) | Add replicated sessions and canonical state digests | Proposed | m02-t02 | src/execution/state.rs; src/execution/sessions.rs; src/execution/digest.rs; src/execution/mod.rs; tests/execution_determinism.rs; Cargo.toml |

## Dependency graph and execution phases

```mermaid
flowchart LR
 A["m00, m01"] --> B["m02-t01"] --> C["m02-t02"] --> D["m02-t03"]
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
