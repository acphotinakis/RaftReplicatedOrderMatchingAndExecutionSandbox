# m06-t01: Implement production owner loop and bounded transport

- Milestone: m06
- State: Proposed
- Dependencies: m04, m05
- [Task map](../../TASK-MAP.md)

## Goal

Implement production owner loop and bounded transport.

## Scope and authority

In scope: architecture.md §7–8; raft-design.md §7, §9. Out of scope: successor tasks, snapshots, membership changes and unrelated ingestion/plotting rewrites. Planner-only documentation edits do not authorize changes outside the active role.

## Decision prerequisites (blocking)

`D-05` (wire format and transport) is **Unresolved** in [architecture.md §12](../../../../specs/architecture.md#12-decision-register). Its acceptance is a blocking prerequisite for this task. Until the project owner explicitly accepts a D-05 policy, this task is **not eligible** and no transport implementation may start.

The default proposed scope, which still requires D-05 acceptance, is length-prefixed frames carrying opaque canonical bytes in `src/transport/wire.rs` with no code generation. Implementing Protobuf/Prost schemas or a `build.rs`/`scripts/build_transport.rs` codegen step before D-05 acceptance is **not authorized**; adding `src/transport/raft.proto` or any `proto/` directory requires an explicit owner decision that extends the edit envelope.

## Deliverables

- `src/node/digest_history.rs`
- `src/common/config.rs`

- `src/node/mod.rs`
- `src/transport/mod.rs`
- `src/transport/wire.rs`
- `src/lib.rs`
- `Cargo.toml`
- `config/cluster.toml`
- `tests/runtime_transport.rs`

Paths that do not yet exist are proposed output locations, not current implementation evidence.

## Observable exit criteria

Single owner serializes node state; bounded frames/queues and peer identity validation hold; driver persists before dependent sends and applies; no I/O enters pure cores.

Guarantee traceability: G1, G2, G3, G4, G5. Use the exact commands and inspection gates in [PLAN.md](PLAN.md); retain revision, nonzero test listing and outputs in REPORT.md/evidence. Reviewer READY and verifier PASS are prerequisites for acceptance. All dependencies must already be accepted.

## Cross-task ownership and acceptance checks

Reuse m00-t03's pure effect coordinator and replay a pinned m04 completion/event history against the production owner adapter. Own request/log-range response correlation and named runtime failpoints before append, after durable majority, after commit, after apply/before reply. Own `node/digest_history.rs`: append one DigestRecord after each applied index before the next apply, retain node/incarnation/index/term/component/log/state hashes and expose Status/DigestsFrom/DigestHistory. Missing-index detection and bounded history retention are explicit; evidence mode must fail on overflow instead of silently dropping records. Own cluster TOML parsing in common/config.rs and a durability mode field: durable (required sync) or memory-only (no physical G3 claim). B3 uses the same core and framed transport with memory adapter; B4 uses durable adapter.

Accept/review framing/limits/correlation first; pure-coordinator runtime integration and configuration second; digest sink/inspection/failpoints third. Test partial frames, oversized input, stale responses, sink failure/gaps, queue limits and simulated/production ordering parity. D-05 remains the only transport-selection gate before starting this task.
