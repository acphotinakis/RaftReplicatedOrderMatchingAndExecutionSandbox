# m06-t01: Implement production owner loop and bounded transport

- Milestone: m06
- State: Proposed
- Dependencies: m04, m05
- [Task map](../../TASK-MAP.md)

## Goal

Implement production owner loop and bounded transport.

## Scope and authority

In scope: architecture.md §7–8; raft-design.md §7, §9. Out of scope: successor tasks, snapshots, membership changes and unrelated ingestion/plotting rewrites. Planner-only documentation edits do not authorize changes outside the active role.

## Deliverables

- `src/node/mod.rs`
- `src/transport/mod.rs`
- `src/transport/rpc.rs`
- `src/lib.rs`
- `proto/raft.proto`
- `build.rs`
- `Cargo.toml`
- `config/cluster.toml`
- `tests/runtime_transport.rs`

Paths that do not yet exist are proposed output locations, not current implementation evidence.

## Observable exit criteria

Single owner serializes node state; bounded frames/queues and peer identity validation hold; driver persists before dependent sends and applies; no I/O enters pure cores.

Guarantee traceability: G1, G2, G3, G4, G5. Use the exact commands and inspection gates in [PLAN.md](PLAN.md); retain revision, nonzero test listing and outputs in REPORT.md/evidence. Reviewer READY and verifier PASS are prerequisites for acceptance. All dependencies must already be accepted.
