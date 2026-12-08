# m06-t01 Execution Report: Production Owner Loop and Bounded Transport

- **Task:** `m06-t01` — Implement production owner loop and bounded transport
- **Base revision:** `b2514f5` (plus `m06-t01` working-tree deliverables)
- **Prerequisite check:**
  - `m05` (`m05-t01..t03`): `Accepted` (`READY` + `PASS` for all three tasks, `docs/milestones/m05-durability/README.md`).
  - `D-05` (`docs/specs/architecture.md` §12): `Accepted 2026-12-08` — length-prefixed frames carrying opaque canonical bytes in `src/transport/wire.rs` over TCP; no Protobuf, no `build.rs`, no codegen.
  - `m04` (`docs/milestones/m04-simulation/README.md`): `m04-t01`, `m04-t02`, and `m04-t03` Increment A are `READY` + `PASS`; `m04-t03` Increment B (TLA+/TLC) is explicitly waived/deferred by the project owner as non-blocking for `m06` entry.

## Summary of Changes Implemented

1. **`Cargo.toml` & `config/cluster.toml` & `src/common/config.rs` & `src/common/mod.rs`**:
   - Pinned `toml = "0.8"` in `Cargo.toml` (no `build.rs` or codegen added).
   - Populated `config/cluster.toml` with the fixed 3-node cluster membership, `durability_mode = "durable"`, election timeout ticks, tick interval, frame/queue bounds, and digest history retention settings.
   - Implemented `ClusterConfig`, `ClusterNodeConfig`, `DurabilityMode` (`Durable` vs `MemoryOnly`), and `ConfigError` in `src/common/config.rs` with strict validation (3 nodes, unique non-zero IDs, valid socket addresses, non-zero bounds).
2. **`src/transport/wire.rs` & `src/transport/mod.rs`**:
   - Implemented bounded 4-byte big-endian length-prefixed framing (`encode_frame`, `FrameDecoder`) and canonical `PeerFrame` (`Hello { node_id }` / `Raft(Message)`) codec carrying `EntryKind::Command(Vec<u8>)` as opaque canonical bytes without re-encoding.
   - Implemented `PeerTransport` and `OutboundTransport` over Tokio TCP with bounded inbound/outbound queues (`try_send` backpressure, `OutboundQueueFull`), `Hello` peer identity handshake validation, and per-frame `msg.from == authenticated_peer` enforcement.
3. **`src/node/digest_history.rs`**:
   - Implemented `DigestSink` appending one `DigestRecord` per contiguous applied index (strict missing-index detection, `RangeEvicted` / `MissingIndex` errors on `digests_from`), bounded capacity with fail-stop `HistoryOverflow` in `evidence_mode = true`, and optional flushed append-only file sink (`runtime/node-N/digest-<incarnation>.log`).
   - Exposed `NodeStatus` (`Status`), `DigestHistorySummary` (`DigestHistory`), and `digests_from` (`DigestsFrom`).
4. **`src/node/mod.rs` & `src/lib.rs`**:
   - Implemented `NodeOwner<P: PersistencePort>` reusing `m00-t03`'s `EffectCoordinator<ReplicationCore>`, executing `Effect::Persist` via `drive_persist_batch` before any dependent `Effect::Send` / `Effect::Apply` / `Effect::Respond`, recording `DigestRecord` after each apply before `Input::Applied` and before the next apply, tracking stale RPC responses (`stale_responses_ignored`), and supporting named runtime failpoints (`BeforeAppend`, `AfterDurableMajority`, `AfterCommit`, `AfterApplyBeforeReply`).
   - Implemented `NodeRuntime` single-owner Tokio event loop (`tokio::select!` over tick, inbound peer messages, client proposals, inspection queries, and shutdown).
   - Exported `pub mod node;` and `pub mod transport;` in `src/lib.rs`; kept `src/raft/` and `src/execution/` free of I/O.
5. **`tests/runtime_transport.rs`**:
   - Added 6 integration tests covering partial frames & oversized/empty/truncated/trailing wire inputs, TCP peer identity validation & outbound queue limits, `DigestSink` missing-index / evidence-mode overflow / owner halt on sink failure, stale `VoteResponse`/`AppendResponse` ignoring & all 4 runtime failpoints, `ClusterConfig` TOML parsing (`durable` vs `memory-only`), and replaying a pinned `m04` `SimulatedCluster` history against a 3-node durable `NodeRuntime` TCP cluster with bit-for-bit `state_digest` and `component_digests` parity.

## Validation Commands & Observed Output

- `cargo fmt --check`: PASS (exit 0)
- `cargo check`: PASS (exit 0)
- `cargo clippy --all-targets`: PASS (exit 0); 28 pre-existing warnings in `market`/`plots`, 0 warnings in `src/node/`, `src/transport/`, `src/common/config.rs`, or `tests/runtime_transport.rs`.
- `cargo test --test runtime_transport -- --list`: PASS; 6 named tests (`6 tests, 0 benchmarks`).
- `cargo test --test runtime_transport`: PASS (`test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out`).

## Deviations from Plan

- None.
