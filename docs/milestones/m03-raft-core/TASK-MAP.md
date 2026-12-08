# m03 task map

## Scope and authority

- Implement terms, voting, and logical elections: raft-design.md §3–4, §8.1–8.4.
- Implement append, heartbeat checks, and suffix repair: raft-design.md §8.5, §8.7.
- Implement safe commitment, no-op and ordered delivery: raft-design.md §8.6, §8.8–9.

## Task decomposition

| ID | Task | State | Dependencies | Outputs |
|---|---|---|---|---|
| [m03-t01](tasks/m03-t01-election/TASK.md) | Implement terms, voting, and logical elections | Accepted | m00 | src/raft/core.rs; src/raft/election.rs; src/raft/timer.rs; tests/raft_election.rs; Cargo.toml |
| [m03-t02](tasks/m03-t02-replication/TASK.md) | Implement append, heartbeat checks, and suffix repair | Accepted | m03-t01 | src/raft/core.rs; src/raft/log.rs; src/raft/replication.rs; src/raft/rpc.rs; tests/raft_replication.rs |
| [m03-t03](tasks/m03-t03-commit-apply/TASK.md) | Implement safe commitment, no-op and ordered delivery | Accepted | m03-t02 | src/raft/core.rs; src/raft/replication.rs; tests/raft_commit.rs |

## Dependency graph and execution phases

```mermaid
flowchart LR
 A["m00"] --> B["m03-t01"] --> C["m03-t02"] --> D["m03-t03"]
```

Confirm predecessors; implement t01 then t02 then t03; review each scoped diff; independently verify before acceptance. Future integration tests must be created by their task, and test listings must contain nonzero relevant cases.

## Risk and invariant matrix

| Requirement | Risk | Evidence |
|---|---|---|
| G1, G5 | Happy-path evidence overstates guarantee | Task-specific adverse scenarios |
| Pure cores | I/O leaks into state transitions | Import inspection and deterministic tests |
| Integer ticks/lots | Rounding or overflow changes economic state | Exact conversion and checked-arithmetic fixtures |
| G4 | Retries duplicate fills | Session outcomes and economic state comparisons |
| G3 | Write confused with sync/commit | Ordered persistence-completion traces on durable adapter |
