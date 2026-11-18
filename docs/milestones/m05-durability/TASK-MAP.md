# m05 task map

## Scope and authority

- Implement bounded checksummed WAL records: raft-design.md §10.1–10.3.
- Recover validated logs without inventing commitment: raft-design.md §10.4–10.5; limitations.md §4.3.
- Validate persistence-before-response at crash boundaries: raft-design.md §9; experiments.md F03,F04,F11,F13,F15,F16.

## Task decomposition

| ID | Task | State | Dependencies | Outputs |
|---|---|---|---|---|
| [m05-t01](tasks/m05-t01-wal/TASK.md) | Implement bounded checksummed WAL records | Proposed | m03 | src/storage/memory.rs; src/storage/sync.rs; src/storage/mod.rs; src/storage/wal.rs; src/storage/hard_state.rs; src/lib.rs; tests/wal_format.rs; Cargo.toml |
| [m05-t02](tasks/m05-t02-recovery/TASK.md) | Recover validated logs without inventing commitment | Proposed | m05-t01 | src/storage/mod.rs; src/storage/recovery.rs; tests/raft_recovery.rs |
| [m05-t03](tasks/m05-t03-failpoints/TASK.md) | Validate persistence-before-response at crash boundaries | Proposed | m05-t02 | src/storage/mod.rs; src/storage/failpoints.rs; tests/storage_crashes.rs; scripts/test_storage_crashes.sh |

## Dependency graph and execution phases

```mermaid
flowchart LR
 A["m03"] --> B["m05-t01"] --> C["m05-t02"] --> D["m05-t03"]
```

Confirm predecessors; implement t01 then t02 then t03; review each scoped diff; independently verify before acceptance. Future integration tests must be created by their task, and test listings must contain nonzero relevant cases.

## Risk and invariant matrix

| Requirement | Risk | Evidence |
|---|---|---|
| G1, G3 | Happy-path evidence overstates guarantee | Task-specific adverse scenarios |
| Pure cores | I/O leaks into state transitions | Import inspection and deterministic tests |
| Integer ticks/lots | Rounding or overflow changes economic state | Exact conversion and checked-arithmetic fixtures |
| G4 | Retries duplicate fills | Session outcomes and economic state comparisons |
| G3 | Write confused with sync/commit | Ordered persistence-completion traces on durable adapter |
