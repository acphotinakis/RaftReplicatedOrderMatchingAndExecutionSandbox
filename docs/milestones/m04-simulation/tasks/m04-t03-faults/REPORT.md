# m04-t03 Execution Report (Increment A: Simulator Fault Matrix)

- **Task:** `m04-t03` — Run protocol fault matrix and bounded formal model (Increment A only)
- **Base HEAD:** `764d589392665491a4263c164649dc6b156f6078` (plus working-tree changes)
- **Status:** Increment A Status: Verified (`PASS`); Increment B (TLA+/TLC): `BLOCKED` (TLC / `tla2tools.jar` unavailable on host)

## Summary of Changes (Increment A)

1. **`tests/simulation_faults.rs`**:
   - Implemented 11 deterministic, non-durable (`SIM_DURABILITY_CLASS = "non-durable"`) fault-matrix tests using fixed seed set `FIXED_SEEDS = [0x0403_0001, 0x0403_0002, 0x0403_0003]`, `EventScheduler::reproduction_hint` failure reporting, and `GlobalObserver` (`R1`–`R11`, `A1`–`A8`) checks:
     - `f01_golden_reference_replay_non_durable` (`F01`)
     - `f02_crash_before_append_retries_once_non_durable` (`F02`)
     - `f05_crash_after_majority_replication_before_commit_non_durable` (`F05`)
     - `f06_crash_after_commit_and_apply_before_response_non_durable` (`F06`)
     - `f07_network_response_loss_on_live_leader_non_durable` (`F07`)
     - `f08_partitioned_stale_leader_reintegration_non_durable` (`F08`)
     - `f09_stale_candidate_reelection_disruptions_non_durable` (`F09`)
     - `f10_unreliable_transport_drop_delay_reorder_non_durable` (`F10`)
     - `f12_divergent_uncommitted_suffix_repair_non_durable` (`F12`)
     - `f14_quorum_loss_two_nodes_dead_halts_progress_non_durable` (`F14`)
     - `fixed_seed_set_replays_identical_histories_non_durable` (fixed-seed replayability across all 3 seeds)
   - `scripts/tla/*` and `scripts/check_model.sh` were intentionally not created or modified (Increment B).

## Validation Commands & Observed Outputs (Increment A)

- `cargo fmt --check`: exit `0`
- `cargo check`: exit `0`
- `cargo clippy --test simulation_faults`: exit `0` (0 warnings in `tests/simulation_faults.rs`; 28 pre-existing warnings in `src/market/` and `src/plots/`)
- `cargo test --test simulation_faults -- --list`: exit `0`, 11 named tests listed (`>= 9` required)
- `cargo test --test simulation_faults`: exit `0`, `11 passed; 0 failed; 0 ignored`


## Increment B Status (TLA+ / TLC Bounded Model)

- **Verdict:** **`BLOCKED`** (host prerequisite missing; no TLC results fabricated).
- **Host Provenance ([evidence/formal/tool-provenance.txt](evidence/formal/tool-provenance.txt)):**
  - JDK present: `openjdk version "25.0.5.0.3" 2026-10-24` (OpenJDK Runtime Environment Homebrew).
  - TLC absent: `tlc not found` on `PATH`, no `tla2tools*.jar` found in `/opt/homebrew`, `/usr/local`, or `$HOME`, and no `/Applications/TLA+*` or Homebrew `tla`/`tlc` formula installed.
- **Impact:** Increment A (`tests/simulation_faults.rs`) remains `READY` + `PASS`. Increment B (`scripts/tla/raft.tla`, `scripts/tla/raft.cfg`, `scripts/check_model.sh`) cannot be executed or verified until `tla2tools.jar` (or `tlc`) is installed on the host.
