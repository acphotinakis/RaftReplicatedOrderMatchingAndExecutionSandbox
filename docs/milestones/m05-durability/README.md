# m05: Implement WAL and crash recovery adapters

- State: Accepted (READY + PASS for all three tasks)
- Predecessors: m03
- Last reviewed: 2026-11-18

## Goal

Implement WAL and crash recovery adapters; establish protocol-prefix prerequisites for G1 and G3 within the fixed three-node failure model. Full acknowledged application recovery and G4 require m02 and are accepted only in m06.

## In scope

- Implement bounded checksummed WAL records.
- Recover validated logs without inventing commitment.
- Validate persistence-before-response at crash boundaries.

## Out of scope

Snapshots, membership changes, real brokerage, cancellation extensions and speculative performance optimization. [Limitations](../../specs/limitations.md) bound claims.

## Authority and design

[Architecture](../../specs/architecture.md), [Raft](../../specs/raft-design.md), [execution](../../specs/execution-model.md), [experiments](../../specs/experiments.md), and proposed [m00 decision gate](../m00-contracts/decisions/0001-executable-baseline.md). [Observed baseline](../BASELINE.md) is not implementation acceptance.

## Exit criteria

1. Canonical record roundtrip and length bounds pass; short writes/interruption handled; hard state/truncation/append flush order is observable in tests.
2. Every byte-cut tail fixture yields approved prefix or refusal; mid-log corruption refuses startup; term/vote restored while commit/apply start at zero.
3. Named append/sync/truncate/rename failpoints produce reproducible subprocess histories; failure halts dependent protocol responses; restart retains the synchronized prefix under documented storage assumptions. Full acknowledged economic effects are checked in m06.

All three tasks require substantive tests/inspection, reviewer READY and verifier PASS. See [TASK-MAP](TASK-MAP.md).
