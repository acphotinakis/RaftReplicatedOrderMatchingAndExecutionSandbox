# m06: Run three real nodes and lockstep replay

- State: Accepted (READY + PASS for all three tasks)
- Predecessors: m04, m05
- Last reviewed: 2026-11-18

## Goal

Run three real nodes and lockstep replay; establish G1, G2, G3, G4, G5 within the fixed three-node failure model.

## In scope

- Implement production owner loop and bounded transport.
- Expose node/replay/inspect CLI and SMA driver.
- Demonstrate real-process leader failure and recovery.

## Out of scope

Snapshots, membership changes, real brokerage, cancellation extensions and speculative performance optimization. [Limitations](../../specs/limitations.md) bound claims.

## Authority and design

[Architecture](../../specs/architecture.md), [Raft](../../specs/raft-design.md), [execution](../../specs/execution-model.md), [experiments](../../specs/experiments.md), and proposed [m00 decision gate](../m00-contracts/decisions/0001-executable-baseline.md). [Observed baseline](../BASELINE.md) is not implementation acceptance.

## Exit criteria

1. Single owner serializes node state; bounded frames/queues and peer identity validation hold; driver persists before dependent sends and applies; no I/O enters pure cores.
2. Existing ingestion commands continue to work; seeded lockstep replay submits Genesis and normalized events; integer SMA crossover has explicit warmup and future-data isolation.
3. Three nodes converge at common applied indexes; kill after apply-before-reply retries once; follower catch-up, quorum loss, stale leader rejoin, and cold restart preserve declared invariants.

All three tasks require substantive tests/inspection, reviewer READY and verifier PASS. See [TASK-MAP](TASK-MAP.md).
