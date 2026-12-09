# m07: Produce reproducible correctness and performance evidence

- State: Accepted (READY + PASS for all three tasks)
- Predecessors: m06
- Last reviewed: 2026-11-18

## Goal

Produce reproducible correctness and performance evidence; establish G1, G2, G3, G4, G5 within the fixed three-node failure model.

## In scope

- Package reproducible correctness campaign.
- Measure four controlled baselines and tail latency.
- Deliver scientific report, demo and verified claims.

## Out of scope

Snapshots, membership changes, real brokerage, cancellation extensions and speculative performance optimization. [Limitations](../../specs/limitations.md) bound claims.

## Authority and design

[Architecture](../../specs/architecture.md), [Raft](../../specs/raft-design.md), [execution](../../specs/execution-model.md), [experiments](../../specs/experiments.md), and proposed [m00 decision gate](../m00-contracts/decisions/0001-executable-baseline.md). [Observed baseline](../BASELINE.md) is not implementation acceptance.

## Exit criteria

1. All non-snapshot scenarios have recorded pass/fail and provenance; memory-only evidence cannot satisfy G3; deterministic comparison uses same applied index and economic projections across runs.
2. B1–B4 share workload and account semantics; open-loop intended-time latency, saturation, repeat counts, CI, CPU/kernel/compiler/flush policy and raw histograms are retained.
3. Every G1–G5 claim links to a recorded campaign; failed/unrun scenarios explicit; model bounds and financial realism limits stated; no HFT or exactly-once delivery claim.

All three tasks require substantive tests/inspection, reviewer READY and verifier PASS. See [TASK-MAP](TASK-MAP.md).
