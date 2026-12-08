# m06-t03 Independent Verification Evidence

- **Task:** `m06-t03` (`docs/milestones/m06-cluster/tasks/m06-t03-process-failover/TASK.md`, `PLAN.md`)
- **Verifier:** `raft-verifier`
- **Git Revision (`HEAD`):** `f581de494637fa3df83746e4cc00e3b91d4a1d39`
- **Platform:** `Darwin Andrews-MacBook-Pro-2.local 25.6.0 Darwin Kernel Version 25.6.0: Fri Jul 31 19:19:08 PDT 2026; root:xnu-12377.161.14~5/RELEASE_ARM64_T6050 arm64`
- **Verdict:** `PASS`

## 1. Formatting, Compilation, and Lint Checks

| Command | Exit Code | Observed Result |
| --- | --- | --- |
| `cargo fmt --check` | `0` | No formatting differences. |
| `cargo check` | `0` | Compiled cleanly (`Finished dev profile`). |
| `cargo clippy --all-targets` | `0` | 0 errors; 28 pre-existing warnings in `src/market/download/checkpoint.rs` and `src/plots/` (`plot_bars.rs`, `plot_quotes.rs`, `plot_tape.rs`, `plot_trades.rs`); 0 warnings in `tests/end_to_end.rs`. |

## 2. Integration Test Target (`tests/end_to_end.rs`)

### Test Listing (`cargo test --test end_to_end -- --list`)

- **Exit Code:** `0`
- **Test Count:** `6` (satisfies `>= 3`)
- **Listed Tests:**
  - `f01_golden_reference_replay_three_nodes_converge: test`
  - `f02_crash_before_append_retries_safely: test`
  - `f04_f05_crash_after_sync_and_after_majority_replication: test`
  - `f06_f07_crash_after_apply_before_reply_and_network_response_loss: test`
  - `f08_f14_supporting_stale_leader_stepdown_and_quorum_loss: test`
  - `f11_f15_follower_catchup_and_full_cluster_cold_restart: test`

### Test Execution (`cargo test --test end_to_end`)

- **Exit Code:** `0`
- **Summary:** `test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.68s`

## 3. Real-Process Failover Driver (`scripts/run_failover.sh`)

- **Command:** `./scripts/run_failover.sh --output docs/milestones/m06-cluster/tasks/m06-t03-process-failover/evidence/`
- **Exit Code:** `0`
- **Observed Output:**
  ```text
  m06-t03 failover run complete (scenario=ALL, durability=non-durable, output=docs/milestones/m06-cluster/tasks/m06-t03-process-failover/evidence/)
  ```
- **Generated Artifacts:**
  - `failover_manifest.txt`:
    - `scenario=ALL`
    - `os=Darwin`
    - `sync_primitive=macos-f-fullfsync-non-reference-platform`
    - `durability_label=non-durable` (honest platform durability label on macOS Darwin)
    - `scenarios_verified=9` (`F01_golden`, `F02_before_append`, `F04_after_sync`, `F05_after_majority`, `F06_after_apply`, `F07_response_loss`, `F11_follower_catchup`, `F15_cold_restart`, `F08_F14_supporting`)
  - Scenario logs: `F01_golden.log`, `F02_before_append.log`, `F04_after_sync.log`, `F05_after_majority.log`, `F06_after_apply.log`, `F07_response_loss.log`, `F08_F14_supporting.log`, `F11_follower_catchup.log`, `F15_cold_restart.log`
  - `cluster_smoke.log`: confirmed 3-node cluster startup with isolated temporary runtime directory and dynamically allocated ports (`51817,51818,51819`), followed by clean child PID shutdown.
  - `end_to_end_test.log`: confirmed 6/6 `end_to_end` tests passed in `1.73s`.

## 4. Architectural & Purity Checks

- **Pure-core isolation (`src/raft/`, `src/execution/`):**
  - `grep -rnE "tokio|std::net|std::fs|Utc::now|SystemTime|TcpStream|TcpListener|File::open" src/raft/ src/execution/` -> exit code `0` (0 matches).
- **D-05 check:**
  - No `build.rs`, no `proto/` directory, and no `prost` or `tonic` dependencies in `Cargo.toml`.

## 5. Final Verdict

**PASS** — All required compilation, lint, integration test, real-process failover lifecycle, durability labeling, and architectural isolation checks succeeded without modification to any source, script, or test files.
