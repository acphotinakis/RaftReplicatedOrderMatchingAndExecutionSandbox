# m00: Freeze contracts and reconcile specification gaps

- State: Proposed
- Predecessors: None
- Last reviewed: 2026-11-18

## Goal

Freeze contracts and reconcile specification gaps; establish G1, G2, G3, G4, G5 within the fixed three-node failure model.

## In scope

- Resolve executable specification decisions.
- Define shared command and outcome contracts.
- Define pure Raft inputs, effects, and completion protocol.

## Out of scope

Snapshots, membership changes, real brokerage, cancellation extensions and speculative performance optimization. [Limitations](../../specs/limitations.md) bound claims.

## Authority and design

[Architecture](../../specs/architecture.md), [Raft](../../specs/raft-design.md), [execution](../../specs/execution-model.md), [experiments](../../specs/experiments.md), and proposed [m00 decision gate](../m00-contracts/decisions/0001-executable-baseline.md). [Observed baseline](../BASELINE.md) is not implementation acceptance.

## Exit criteria

1. Review acceptance records with no unresolved mandatory wire, effect ordering, recovery, or execution policy fields.
2. Newtypes reject invalid tick/lot bounds; versioned envelope round-trips canonically; same key with different payload has a defined outcome.
3. Pure step interface exposes persistence tokens and applied acknowledgments; test proves dependent sends cannot escape before completion.

All three tasks require substantive tests/inspection, reviewer READY and verifier PASS. See [TASK-MAP](TASK-MAP.md).
