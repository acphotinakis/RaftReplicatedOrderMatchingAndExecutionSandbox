# m04-t02 Independent Verification Record

- **Task:** `m04-t02` — Wire committed application and retrying clients
- **Verifier:** `raft-verifier`
- **Base HEAD:** `764d589392665491a4263c164649dc6b156f6078`
- **Verdict:** `PASS`

## Verification Gate Results

| Gate | Command | Outcome | Evidence |
| --- | --- | --- | --- |
| Revision | `git rev-parse HEAD` | `764d589392665491a4263c164649dc6b156f6078` (exit 0) | [revision.txt](revision.txt) |
| Working Tree | `git status -s` | Scoped deliverables only (exit 0) | [status.txt](status.txt) |
| Artifact Digests | `shasum -a 256 ...` | Recorded for all 5 deliverables (exit 0) | [source-sha256.txt](source-sha256.txt) |
| Formatting | `cargo fmt --check` | Pass (exit 0, clean) | [fmt.txt](fmt.txt) |
| Compilation | `cargo check` | Pass (exit 0) | [check.txt](check.txt) |
| Linting | `cargo clippy --all-targets` | Pass (exit 0; 0 warnings in scoped/pure modules) | [clippy.txt](clippy.txt) |
| Test Listing | `cargo test --test cluster_simulation -- --list` | Pass (exit 0; 5 tests listed, `>= 3` required) | [list.txt](list.txt) |
| Integration Suite | `cargo test --test cluster_simulation` | Pass (exit 0; `5 passed; 0 failed; 0 ignored`) | [cluster_simulation.txt](cluster_simulation.txt) |
| Regression Suite | `cargo test --test simulator_replay` | Pass (exit 0; `8 passed; 0 failed; 0 ignored`) | [simulator_replay.txt](simulator_replay.txt) |
| Purity Check | `grep -rnE "tokio\|std::fs\|std::net\|TcpListener\|TcpStream\|SystemTime\|Utc::now\|Instant\|rand::" src/raft/ src/execution/ src/simulator/ src/client/` | Clean (`CLEAN (exit 1)`) | [required-purity.txt](required-purity.txt) |
| Reviewer Gate | Independent `raft-reviewer` | `READY` (0 Critical/High/Medium, 3 Low) | [review.md](review.md) |

## Architectural Invariants & Certification Notes

- **Log Agreement (`G1`) & Deterministic State (`G2`):** Verified by `genesis_and_market_events_replicate_with_per_index_digest_parity`, `f10_unreliable_transport_converges_with_observer_parity`, and `deliberate_observer_mismatch_fails` via `GlobalObserver` per-index log/state digest parity checks.
- **Effectively-Once Execution (`G4`):** Verified by `retry_after_lost_response_and_leader_failover_executes_once` (`RetryingClient` retries identical `(client_id, request_sequence)` bytes after dropped `ApplyResponse` and leader failover, yielding one logical order and the original outcome).
- **Conditional Liveness (`G5`) & Non-Durable Certification (`F10`, `F14`):**
  - `F10` (`f10_unreliable_transport_converges_with_observer_parity`): Certifies convergence and observer parity under unreliable transport faults with explicit `SIM_DURABILITY_CLASS = "non-durable"` labeling (`experiments.md` §9.1).
  - `F14` (`f14_quorum_loss_halts_commit_and_apply`): Certifies no-majority progress prohibition when quorum is lost, with explicit `SIM_DURABILITY_CLASS = "non-durable"` labeling.
- **Pure Core & Numeric Purity:** Zero async/Tokio, filesystem, socket, wall-clock, or non-deterministic RNG imports in `src/raft/`, `src/execution/`, `src/simulator/`, and `src/client/`. Zero `f32`/`f64` usage in pure modules.
