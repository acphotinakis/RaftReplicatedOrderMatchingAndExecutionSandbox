# m04-t02 Execution Report

- **Task:** `m04-t02` — Wire committed application and retrying clients
- **Base HEAD:** `5323a2abad85b3b8c9b9c5d9b3791769ad9a3603` (plus working-tree changes)
- **Status:** Verified (PASS)

## Summary of Changes

1. **`src/client/mod.rs`**:
   - Implemented `RetryingClient` (`D-09`, `execution-model.md` §10) assigning `(client_id, request_sequence)`, encoding canonical `Request` bytes once, and retrying identical bytes with seeded jittered backoff on `NotLeader`, `Retryable`, and `Timeout` until a definitive `ApplyResponse` advances `next_sequence`.
   - Retains `ClientAttempt` history for `G4` / `F07` auditability.
2. **`src/simulator/cluster.rs`**:
   - Implemented `SimulatedCluster` wiring `EffectCoordinator<ReplicationCore>`, `AppState`, `SimulatedNetwork`, `SimulatedStorage`, `EventScheduler<ClusterEvent>`, and `GlobalObserver`.
   - Correlates `PersistBatch` -> `PersistComplete(token)` -> `Input::PersistCompleted(token)`, `Effect::Apply` -> `log_prefix_digest` + `state_digests` + `GlobalObserver::{record_digest, observe_app_state}` -> `Input::Applied`, and `Effect::Respond` -> `ClientReply` (with `drop_next_client_responses` fault injection).
   - Supports `crash_node` and `restart_node` (replaying committed prefix from recovered storage in a fresh incarnation).
   - Explicitly labels all evidence `SIM_DURABILITY_CLASS = "non-durable"` (`experiments.md` §9.1).
3. **`src/simulator/mod.rs`** & **`src/lib.rs`**:
   - Exported `pub mod cluster;` and `pub mod client;`.
4. **`tests/cluster_simulation.rs`**:
   - Added 5 integration tests:
     - `genesis_and_market_events_replicate_with_per_index_digest_parity`
     - `retry_after_lost_response_and_leader_failover_executes_once`
     - `deliberate_observer_mismatch_fails`
     - `f10_unreliable_transport_converges_with_observer_parity` (non-durable)
     - `f14_quorum_loss_halts_commit_and_apply` (non-durable)

## Validation Commands & Observed Outputs

- `cargo fmt --check`: exit `0`
- `cargo check`: exit `0`
- `cargo clippy --test cluster_simulation`: exit `0` (28 pre-existing warnings in `src/market/` and `src/plots/`, 0 warnings in `src/simulator/cluster.rs`, `src/client/mod.rs`, and `tests/cluster_simulation.rs`)
- `cargo test --test cluster_simulation -- --list`: exit `0`, 5 named tests listed (`>= 3` required)
- `cargo test --test cluster_simulation`: exit `0`, `5 passed; 0 failed; 0 ignored`
- `cargo test --test simulator_replay`: exit `0`, `8 passed; 0 failed; 0 ignored`

## Checklist Progress

- 5 of 5 checklist items in `PLAN.md` completed.
- Independent `raft-reviewer` verdict: `READY` (`evidence/review.md`).
- Independent `raft-verifier` verdict: `PASS` (`evidence/verification.md`).
