# m02: Implement deterministic matching and portfolio state

- State: Accepted (READY + PASS for all three tasks)
- Predecessors: m00, m01
- Last reviewed: 2026-11-18

## Goal

Implement deterministic matching and portfolio state; establish G2, G4 within the fixed three-node failure model.

## In scope

- Implement limit-order book and quote liquidity.
- Apply reservations and settlement atomically.
- Add replicated sessions and canonical state digests.

## Out of scope

Snapshots, membership changes, real brokerage, cancellation extensions and speculative performance optimization. [Limitations](../../specs/limitations.md) bound claims.

## Authority and design

[Architecture](../../specs/architecture.md), [Raft](../../specs/raft-design.md), [execution](../../specs/execution-model.md), [experiments](../../specs/experiments.md), and proposed [m00 decision gate](../m00-contracts/decisions/0001-executable-baseline.md). [Observed baseline](../BASELINE.md) is not implementation acceptance.

## Exit criteria

1. Price-time priority, partial fills, quote expiry, bid-before-ask processing and resting remainders match golden traces; trades update reference only.
2. Plan-before-mutate rejection leaves economic state unchanged; checked arithmetic and conservation hold after every fill; no negative available balances or overfills.
3. Duplicate requests return original outcomes without repeat effects; sequences follow contract; repeated prefix application produces identical component SHA-256 digests.

All three tasks require substantive tests/inspection, reviewer READY and verifier PASS. See [TASK-MAP](TASK-MAP.md).
