# m06-t01 implementation plan

Status: Proposed. [Contract](TASK.md). Dependencies: m04, m05.

## Baseline evidence

[Observed baseline](../../../BASELINE.md), reviewed 2026-11-18, HEAD 1ddd700 plus working-tree changes. Tokio/Reqwest exist for ingestion; no node process, peer transport, or protocol schema exists. No future scenario is already validated. Reinspect files and predecessor reports before starting.

## Architectural assumptions and decisions

architecture.md §7–8; raft-design.md §7, §9. Resolve mandatory ambiguities through the [m00 ADR](../../../m00-contracts/decisions/0001-executable-baseline.md). All economic changes traverse committed commands; integer i64 ticks and integer lots; seeded PRNG; no Tokio/sockets/filesystem/wall clock in pure raft/execution cores. No proposal here silently becomes an accepted decision. This task is not eligible to start while any decision it depends on remains Proposed or Unresolved in the m00 ADR or the architecture.md §12 decision register.

**Blocking decision:** D-05 (wire format and transport) is Unresolved. The task is **not eligible** while D-05 is Unresolved/Proposed, and Protobuf/Prost codegen is not authorized before D-05 acceptance. The proposed default is hand-rolled length-prefixed frames over opaque canonical bytes in `src/transport/wire.rs` ; any other envelope, `src/transport/raft.proto` , or `scripts/build_transport.rs` requires an explicit owner-accepted D-05 policy and an edit-envelope extension.

## File changes

* `src/node/digest_history.rs`: owned output; modify if supplied by a predecessor, otherwise create.
* `src/common/config.rs`: owned output; modify if supplied by a predecessor, otherwise create.

* `src/node/mod.rs`: proposed new file; confirm absence before creation.
* `src/transport/mod.rs`: proposed new file; confirm absence before creation.
* `src/transport/wire.rs`: proposed new file; confirm absence before creation; carries length-prefixed frames of opaque canonical bytes.
* `src/lib.rs`: existing file to modify; some are empty stubs.
* `Cargo.toml`: existing file to modify; no build script or codegen target is added before D-05 acceptance.
* `config/cluster.toml`: existing file to modify; preserve unrelated configuration.
* `tests/runtime_transport.rs`: proposed new file; confirm absence before creation.

No `src/transport/raft.proto` , `proto/` directory, root `build.rs` , or `scripts/build_transport.rs` is authorized under the unresolved D-05 proposal. Do not add a package `build` setting.

## Dependency-ordered atomic checklist

* [ ] Confirm predecessor evidence and relevant contract. Condition: architecture.md §7–8; raft-design.md §7, §9 assumptions and required decisions recorded, and D-05 explicitly accepted by the project owner. Do not start implementation while D-05 remains Unresolved/Proposed.
* [ ] Implement production owner loop and bounded transport in scoped deliverables. Condition: Single owner serializes node state; bounded frames/queues and peer identity validation hold; driver persists before dependent sends and applies; no I/O enters pure cores.
* [ ] Add substantive adverse fixtures to runtime_transport. Condition: nonzero listed cases and assertions that detect the named regressions.
* [ ] Execute validation commands below. Condition: exact revision/output and existing-versus-new warnings recorded in REPORT.md.
* [ ] Obtain reviewer READY, resolve findings, and independent verifier PASS. Condition: no pending required exit criterion.

## Exact validation commands

The integration target below is PLANNED, not baseline coverage. The task must create it and list nonzero cases; a zero-match filter is never success.

```bash
export PATH="/opt/homebrew/bin:$HOME/.cargo/bin:$PATH"
cargo fmt --check
cargo check
cargo clippy --all-targets
test "$(cargo test --test runtime_transport -- --list | grep -c ': test$')" -ge 4   # nonzero listed cases; a zero-test target is never success
cargo test --test runtime_transport
```

Loopback/process tests require socket permissions. Record environment blocks without skipping or weakening assertions.

## Residual risks and rollback

Adversarial schedules and incomplete contracts can invalidate apparently correct happy paths. Preserve unrelated working-tree changes. Keep task changes isolated and revert only owned increments if review fails. Do not modify tests to conceal protocol or storage failures.

## Cross-task ownership and acceptance checks

Reuse m00-t03's pure effect coordinator and replay a pinned m04 completion/event history against the production owner adapter. Own request/log-range response correlation and named runtime failpoints before append, after durable majority, after commit, after apply/before reply. Own `node/digest_history.rs` : append one DigestRecord after each applied index before the next apply, retain node/incarnation/index/term/component/log/state hashes and expose Status/DigestsFrom/DigestHistory. Missing-index detection and bounded history retention are explicit; evidence mode must fail on overflow instead of silently dropping records. Own cluster TOML parsing in common/config.rs and a durability mode field: durable (required sync) or memory-only (no physical G3 claim). B3 uses the same core and framed transport with memory adapter; B4 uses durable adapter.

Accept/review framing/limits/correlation first; pure-coordinator runtime integration and configuration second; digest sink/inspection/failpoints third. Test partial frames, oversized input, stale responses, sink failure/gaps, queue limits and simulated/production ordering parity. D-05 remains the only transport-selection gate before starting this task.
