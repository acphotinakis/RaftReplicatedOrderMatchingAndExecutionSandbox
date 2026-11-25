# m01: Make historical datasets replayable

- State: Accepted (READY + PASS for all three tasks)
- Predecessors: m00
- Last reviewed: 2026-11-18

## Goal

Make historical datasets replayable; establish G2, G4 within the fixed three-node failure model.

## In scope

- Normalize raw records into exact integer events.
- Publish immutable traces and verified manifests.
- Build explicit OHLCV adapter and strategy information boundary.

## Out of scope

Snapshots, membership changes, real brokerage, cancellation extensions and speculative performance optimization. [Limitations](../../specs/limitations.md) bound claims.

## Authority and design

[Architecture](../../specs/architecture.md), [Raft](../../specs/raft-design.md), [execution](../../specs/execution-model.md), [experiments](../../specs/experiments.md), and proposed [m00 decision gate](../m00-contracts/decisions/0001-executable-baseline.md). [Observed baseline](../BASELINE.md) is not implementation acceptance.

## Exit criteria

1. Representable decimal prices map exactly to ticks; invalid/nonrepresentable inputs fail; timestamps and tie order remain stable.
2. Identical normalized inputs produce identical event bytes/hash; changing or truncating a trace fails verification before replay.
3. Opening quote then liquidity-clear ordering is fixed; spread/size/collar parameters are recorded; future open never reaches strategy decision callback.

All three tasks require substantive tests/inspection, reviewer READY and verifier PASS. See [TASK-MAP](TASK-MAP.md).

## Acceptance record — 2026-11-25

All three m01 tasks have implementation reports, independent reviewer READY and
verifier PASS records: [normalization](tasks/m01-t01-normalize/REPORT.md),
[manifest](tasks/m01-t02-manifest/REPORT.md), and
[bar adapter](tasks/m01-t03-bar-adapter/REPORT.md). The m01-t03 verifier notes
that actual GTC state/digest preservation requires the execution state machine;
that is an expected downstream m02 integration check, not an incomplete m01
deliverable. Acceptance does not establish replicated execution guarantees.
