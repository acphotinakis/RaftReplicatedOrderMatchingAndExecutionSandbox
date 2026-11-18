# m00-t03: Define pure Raft inputs, effects, and completion protocol

- Milestone: m00
- State: Proposed
- Dependencies: m00-t02
- [Task map](../../TASK-MAP.md)

## Goal

Define pure Raft inputs, effects, and completion protocol.

## Scope and authority

In scope: raft-design.md §4–7, §9. Out of scope: successor tasks, snapshots, membership changes and unrelated ingestion/plotting rewrites. Planner-only documentation edits do not authorize changes outside the active role.

## Deliverables

- `src/raft/mod.rs`
- `src/raft/core.rs`
- `src/raft/rpc.rs`
- `src/lib.rs`

Paths that do not yet exist are proposed output locations, not current implementation evidence.

## Observable exit criteria

Pure step interface exposes persistence tokens and applied acknowledgments; test proves dependent sends cannot escape before completion.

Guarantee traceability: G1, G2, G3, G4, G5. Use the exact commands and inspection gates in [PLAN.md](PLAN.md); retain revision, nonzero test listing and outputs in REPORT.md/evidence. Reviewer READY and verifier PASS are prerequisites for acceptance. All dependencies must already be accepted.
