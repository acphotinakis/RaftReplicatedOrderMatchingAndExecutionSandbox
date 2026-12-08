# m04: Integrate cores in deterministic fault simulation

- State: Proposed
- Predecessors: m02, m03
- Last reviewed: 2026-11-18

## Goal

Integrate cores in deterministic fault simulation; establish G1, G2, G4, G5 within the fixed three-node failure model.

## In scope

- Build seeded simulator and memory adapters.
- Wire committed application and retrying clients.
- Run protocol fault matrix and bounded formal model.

## Out of scope

Snapshots, membership changes, real brokerage, cancellation extensions and speculative performance optimization. [Limitations](../../specs/limitations.md) bound claims.

## Authority and design

[Architecture](../../specs/architecture.md), [Raft](../../specs/raft-design.md), [execution](../../specs/execution-model.md), [experiments](../../specs/experiments.md), and proposed [m00 decision gate](../m00-contracts/decisions/0001-executable-baseline.md). [Observed baseline](../BASELINE.md) is not implementation acceptance.

## Exit criteria

1. Event priority includes stable tie-break; drops/duplicates/reordering and asymmetric partitions replay identically from seed; memory crash loses unsynced writes only by explicit model.
2. Genesis and market events enter log; only committed entries apply; retry after response loss yields one logical order and original outcome at successor.
3. F01,F02,F05–F10,F12,F14 pass under simulated storage assumptions; every failure records seed/history; bounded model checks declared invariants with retained TLC output.

All three tasks require substantive tests/inspection, reviewer READY and verifier PASS. See [TASK-MAP](TASK-MAP.md).

## Owner waiver for m06 entry — 2026-12-08

`m04-t01`, `m04-t02`, and `m04-t03` Increment A (simulator fault matrix) have `REPORT.md`, reviewer `READY`, and verifier `PASS`. `m04-t03` Increment B (bounded TLA+/TLC model) remains `INCOMPLETE` and is explicitly waived/deferred by the project owner as non-blocking for `m06-cluster` entry; `m04` remains `Proposed` until Increment B is completed later.
