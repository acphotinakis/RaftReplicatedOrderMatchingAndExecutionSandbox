# m04-t02: Wire committed application and retrying clients

- Milestone: m04
- State: Proposed
- Dependencies: m04-t01
- [Task map](../../TASK-MAP.md)

## Goal

Wire committed application and retrying clients.

## Scope and authority

In scope: execution-model.md §1, §10–11; raft-design.md §8.9. Out of scope: successor tasks, snapshots, membership changes and unrelated ingestion/plotting rewrites. Planner-only documentation edits do not authorize changes outside the active role.

## Deliverables

- `src/simulator/mod.rs`

- `src/simulator/cluster.rs`
- `src/client/mod.rs`
- `src/lib.rs`
- `tests/cluster_simulation.rs`

Paths that do not yet exist are proposed output locations, not current implementation evidence.

## Observable exit criteria

Genesis and market events enter log; only committed entries apply; retry after response loss yields one logical order and original outcome at successor.

Guarantee traceability: G1, G2, G4, G5. Use the exact commands and inspection gates in [PLAN.md](PLAN.md); retain revision, nonzero test listing and outputs in REPORT.md/evidence. Reviewer READY and verifier PASS are prerequisites for acceptance. All dependencies must already be accepted.

## Cross-task ownership and acceptance checks

Use the m00-t03 pure effect coordinator for simulated node scheduling and m04-t01 observer for invariant/digest history. Correlate all completion callbacks; the production runtime must reuse this ordering contract. This task certifies non-durable F10 transport faults and F14 no-majority progress prohibition under experiments §9.1.

Compare per-index state/log digests across all simulated nodes; inject deliberate observer mismatches and require failure. Retry after lost apply response produces one logical effect. Preserve the explicit non-durable evidence label.
