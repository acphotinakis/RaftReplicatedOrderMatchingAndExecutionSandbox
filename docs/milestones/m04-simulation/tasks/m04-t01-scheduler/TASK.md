# m04-t01: Build seeded simulator and memory adapters

- Milestone: m04
- State: Proposed
- Dependencies: m02, m03
- [Task map](../../TASK-MAP.md)

## Goal

Build seeded simulator and memory adapters.

## Scope and authority

In scope: architecture.md §7–8; experiments.md §7.1. Out of scope: successor tasks, snapshots, membership changes and unrelated ingestion/plotting rewrites. Planner-only documentation edits do not authorize changes outside the active role.

## Deliverables

- `src/simulator/observer.rs`
- `Cargo.toml`

- `src/simulator/mod.rs`
- `src/simulator/network.rs`
- `src/simulator/storage.rs`
- `src/lib.rs`
- `tests/simulator_replay.rs`

Paths that do not yet exist are proposed output locations, not current implementation evidence.

## Observable exit criteria

Event priority includes stable tie-break; drops/duplicates/reordering and asymmetric partitions replay identically from seed; memory crash loses unsynced writes only by explicit model.

Guarantee traceability: G1, G2, G4, G5. Use the exact commands and inspection gates in [PLAN.md](PLAN.md); retain revision, nonzero test listing and outputs in REPORT.md/evidence. Reviewer READY and verifier PASS are prerequisites for acceptance. All dependencies must already be accepted.

## Cross-task ownership and acceptance checks

Own the global invariant observer in `simulator/observer.rs`, consuming the shared pure `DigestRecord` defined by m00-t02 in common/types.rs, with index, term, node/incarnation and canonical component/log/state digests. Retain per-applied-index histories, and compare every shared applied index across nodes; gaps and conflicting prefixes fail. The observer checks R1–R11 and A1–A8 where the relevant state exists: election uniqueness, monotonic terms/indices, pairwise log matching, leader-completeness ledger and economic invariants. No filesystem sink enters pure cores. Reuse the PRNG frozen by m00-t03/m03-t01; Cargo.toml changes are allowed only for the simulator's explicitly needed dependency/features.

Inject intentional log/state mismatches, missing digest indexes, same-index/different-term, seed replay and stable event ties. The modeled storage follows architecture §8.3 and ADR WAL assumptions: synchronized bytes survive modeled crash, unsynced bytes may survive or be lost, corruption is a separately labeled fault; no simulation establishes physical G3.
