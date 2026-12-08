# m05-t03 Review Record

- **Task:** `m05-t03` — Validate persistence-before-response at crash boundaries
- **Reviewer:** `raft-reviewer`
- **Verdict:** **READY** (2 LOW non-blocking notes)
- **Reviewed revision:** `04d5f09` (plus `m05-t03` working-tree deliverables)

## Summary

- `src/storage/failpoints.rs` and `src/storage/mod.rs` implement `FailpointIo<S>` wrapping `StorageIo` at all named crash/error boundaries (`AppendWrite`, `SyncAppend`, `TruncateSetLen`, `SyncTruncate`, `SyncHardState`, `RenameHardState`), record `FailpointEvent` histories, and expose `PlatformDurabilityReport` labeling non-Linux hosts `non-durable` (`g3_certifiable = false`).
- `tests/storage_crashes.rs` exercises 7 subprocess/failpoint scenarios proving failed persistence emits no `PersistCompleted` and releases no dependent `Effect::Send`, and restart via `recover_node_os` retains only the synchronized prefix.
- `scripts/test_storage_crashes.sh` runs the 7-scenario crash matrix with `--seed <N> --output <DIR>` and verifies nonempty `.log` histories and `manifest.txt`.

## Non-Blocking Notes (LOW)

1. **LOW — Platform scope:** Local verification runs on macOS (`Darwin`), where `PlatformDurabilityReport` and `manifest.txt` report `durability_label=non-durable` and `g3_certifiable=false`. Linux reference durability certification (G3) remains deferred to Linux hardware runs.
2. **LOW — Economic/cluster scope:** Subprocess crash tests validate storage-layer persistence-before-response and `EffectCoordinator` ordering (`commit_index = 0`); full F04/F11/F15 cluster replication and economic invariants belong to `m06-t03`.
