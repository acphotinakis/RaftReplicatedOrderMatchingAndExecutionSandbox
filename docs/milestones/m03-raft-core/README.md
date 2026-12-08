# m03: Implement pure restricted Raft

- State: Accepted (READY + PASS for all three tasks)
- Predecessors: m00
- Last reviewed: 2026-11-18

## Goal

Implement pure restricted Raft; establish G1, G5 within the fixed three-node failure model.

## In scope

- Implement terms, voting, and logical elections.
- Implement append, heartbeat checks, and suffix repair.
- Implement safe commitment, no-op and ordered delivery.

## Out of scope

Snapshots, membership changes, real brokerage, cancellation extensions and speculative performance optimization. [Limitations](../../specs/limitations.md) bound claims.

## Authority and design

[Architecture](../../specs/architecture.md), [Raft](../../specs/raft-design.md), [execution](../../specs/execution-model.md), [experiments](../../specs/experiments.md), and proposed [m00 decision gate](../m00-contracts/decisions/0001-executable-baseline.md). [Observed baseline](../BASELINE.md) is not implementation acceptance.

## Exit criteria

1. Seed replay reproduces timeout draws; only eligible candidates win; duplicate votes count once; denied/stale traffic does not reset timers.
2. Empty AppendEntries undergo prefix checks; only real conflicts truncate; committed entries never truncate; stale replies cannot invent match progress.
3. Self counts only after persistence completion; direct commitment requires current term; leader no-op advances prior prefix; applies remain contiguous without duplicate in-flight delivery.

All three tasks require substantive tests/inspection, reviewer READY and verifier PASS. See [TASK-MAP](TASK-MAP.md).
