# m03-t03 implementation report

Base revision `b6f72d132a7131498e9b4c4bdbe651d16df000f5` plus scoped working-tree changes. Predecessor `m03-t02` report records reviewer READY and verifier PASS. Independent review and verification for `m03-t03` are pending.

## Summary of changes

- **`src/raft/replication.rs`**:
  - Added self-persistence tracking (`self_synchronized_index`, `pending_sync`) so the leader only counts its own log entries toward majority quorum after `Input::PersistCompleted` matches the emitted batch token, and clamps `self_synchronized_index` on follower truncation.
  - Updated `become_leader` to append a current-term `EntryKind::Noop` at `last_index + 1` and emit a `PersistBatch` (with `next_index[p]` initialized to the `Noop` index so initial `AppendEntries` replicates it).
  - Implemented leader `advance_commit` enforcing the Raft §5.4.2 current-term commitment rule (`self_synchronized_index >= N`, at least one peer `match_index >= N`, and `log[N].term == current_term`), which indirectly commits prior-term prefixes once the current-term `Noop` or command commits.
  - Updated follower `append_request` to advance `commit_index` from `leader_commit` bounded by `correlation.last_log_index` (the verified request end).
  - Implemented `propose`, `emit_apply`, `applied`, and step-down proposal drainage: `Propose` on non-leader returns `Reply::NotLeader`; on leader it appends `EntryKind::Command`, records `pending_proposals`, emits a `PersistBatch`, and sends to idle peers. `emit_apply` emits contiguous `Apply` deliveries starting at `queued_apply + 1` up to `committed`, `applied` emits `Reply::Applied` only when still leader in the proposal term, and step-down drains `pending_proposals` with `Reply::Retryable`.
  - Updated `ReplicationCore::status()` to populate `commit_term` from `log.term(committed)` when `committed > 0`.
- **`src/raft/core.rs`**: No changes required; existing `RaftCore` / `CoreStatus` / `Input` contracts already match `m03-t03`.
- **`tests/raft_commit.rs`**: Created 7 deterministic coordinator-driven tests (no disk adapter) covering persistence-before-send/self-quorum and `PersistFailed`, the Raft §5.4.2 current-term commitment rule, leader `Noop` advancing prior-term prefixes, delayed contiguous apply without duplicate in-flight delivery, step-down success suppression before/during `Apply`, follower `leader_commit` bounding, and non-leader `Propose` rejection.
- **`tests/raft_replication.rs`**: Updated `f08_higher_term_stepdown_and_repair_persist_together`, `leader()`, `f12_backtracking_correlates_and_rejects_invented_success`, and `heartbeat_retry_preserves_inflight_identity_and_delayed_response` to synchronize the leader `Noop` persistence batch emitted on election win and expect `match_index == 4` (the `Noop` index).

## Checklist status

- 4 of 5 `PLAN.md` checklist items completed (`Confirm predecessor evidence`, `Implement safe commitment, no-op and ordered delivery`, `Add substantive adverse fixtures`, `Execute validation commands`).
- Remaining item: independent reviewer `READY` and verifier `PASS`.

## Observed validation gates

All commands executed after final code/test edits on `b6f72d132a7131498e9b4c4bdbe651d16df000f5`:

- `cargo fmt --check`: exit 0
- `cargo check`: exit 0
- `cargo clippy --all-targets`: exit 0 (28 existing unrelated warnings in `src/market/` and `src/plots/`; 0 warnings in `src/raft/` or `tests/`)
- `cargo test --test raft_commit -- --list`: 7 tests listed (`test "$(cargo test --test raft_commit -- --list | grep -c ': test$')" -ge 4` exited 0)
- `cargo test --test raft_commit`: 7 passed, 0 failed
- `cargo test --test raft_election`: 8 passed, 0 failed
- `cargo test --test raft_replication`: 8 passed, 0 failed
- `cargo test --test raft_contracts`: 21 passed, 0 failed
- `grep -rnE "tokio|std::fs|std::net|SystemTime|Utc::now|f32|f64" src/raft/`: 0 matches (`PURE_OK`)

## Residual risks and notes

- `tests/raft_commit.rs` exercises `EffectCoordinator<ReplicationCore>` with deterministic `PersistCompleted`/`PersistFailed` and `Applied` inputs rather than a physical WAL or simulated network; physical durability (`G3`) and multi-node fault-matrix runs belong to `m04` and `m05`.

## Independent review and verification

Reviewer **READY** (0 findings); see [review](evidence/review.md). Independent verifier **PASS** on the reviewed source; see [verification and raw logs](evidence/verification.md). All required gates passed (`cargo fmt --check`, `cargo check`, `cargo clippy --all-targets`, 7 listed/passed `raft_commit` tests, 8 passed `raft_election` tests, 8 passed `raft_replication` tests, 21 passed `raft_contracts` tests, and zero matches in the `src/raft/` purity grep). Clippy reported 28 existing unrelated market/plot warnings and none in `src/raft/` or `tests/`. Final verdict: **PASS**.
