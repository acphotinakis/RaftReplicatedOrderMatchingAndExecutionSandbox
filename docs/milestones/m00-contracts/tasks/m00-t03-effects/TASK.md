# m00-t03: Define pure Raft inputs, effects, and completion protocol

- Milestone: m00
- State: Accepted (reviewer READY and verifier PASS; recorded 2026-11-23)
- Dependencies: m00-t02
- [Task map](../../TASK-MAP.md)

## Goal

Define pure Raft inputs, effects, and completion protocol.

## Scope and authority

In scope: raft-design.md §4–7, §9. Out of scope: successor tasks, snapshots, membership changes and unrelated ingestion/plotting rewrites. Planner-only documentation edits do not authorize changes outside the active role.

## Decision prerequisites (blocking)

The ADR already accepts single-token persistence, FIFO/reentrant effect ordering, one in-flight application with matching completion, client success after apply, and response correlation. These policies are not unresolved owner choices. This task implements the pure APIs after m00-t02's reviewed payload/types/codec outputs; its own interface and adversarial tests are required before consumers. `D-05` remains Unresolved: this task freezes pure RPC/log metadata contracts, not an on-wire representation; wire framing belongs to m06-t01 and cannot be implemented before D-05 acceptance.

## Deliverables

- `src/common/rng.rs`
- `src/common/mod.rs`

- `src/raft/effects.rs`

- `src/raft/mod.rs`
- `src/raft/core.rs`
- `src/raft/rpc.rs`
- `src/lib.rs`
- `tests/raft_contracts.rs`

Paths that do not yet exist are proposed output locations, not current implementation evidence.

## Observable exit criteria

Pure step interface exposes persistence tokens, applied acknowledgments, request/log-range correlation and `rng_seed: u64`; a single seedable PRNG implementation/location is pinned for both core and simulator. Tests prove dependent sends cannot escape before completion, wrong/duplicate tokens release nothing, older Ready effects precede reentrant callbacks, and delivered/applied cursors cannot double-apply an index.

Guarantee traceability: G1, G2, G3, G4, G5. Use the exact commands and inspection gates in [PLAN.md](PLAN.md); retain revision, nonzero test listing and outputs in REPORT.md/evidence. Reviewer READY and verifier PASS are prerequisites for acceptance. All dependencies must already be accepted.

## Cross-task ownership and acceptance checks

Own the pure FIFO effect coordinator in `src/raft/effects.rs`, exported through `raft/mod.rs`. It governs Ready ordering, PersistToken validation, one in-flight apply and matching outcomes without I/O. m04-t02 and m06-t01 reuse this coordinator rather than reimplement ordering. Pin the seedable PRNG algorithm/type location at this API freeze; m03-t01 owns the corresponding Cargo dependency if one is needed. Simulator reuses that pinned implementation. Keep `raft/node.rs`, `raft/transport.rs`, and `raft/storage.rs` unexported reserved placeholders: production I/O belongs outside `raft`.

Use deterministic completion-event fixtures for withheld sends, duplicate/wrong tokens, multi-entry contiguous delivery, delayed apply completion, step-down and reentrant callback ordering. Contract tests establish ordering only, not physical G3 durability.

The seedable generator is owned in common/rng.rs and exported here so Raft and simulation reuse the same algorithm. Use a pinned, reviewed std-only generator for deterministic experiments (not cryptography), with seed/output golden vectors; m03-t01 and m04-t01 do not add competing algorithms or reseeding.
