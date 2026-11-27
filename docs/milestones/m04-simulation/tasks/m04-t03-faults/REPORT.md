# m04-t03 Execution Report (Increment A: Simulator Fault Matrix)

- **Task:** `m04-t03` — Run protocol fault matrix and bounded formal model (Increment A only)
- **Base HEAD:** `764d589392665491a4263c164649dc6b156f6078` (plus working-tree changes)
- **Status:** Increment A Status: Verified (`PASS`); Increment B (TLA+/TLC): `INCOMPLETE` (files authored; TLC run cancelled by user before completion)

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

- **Verdict:** **`INCOMPLETE`** (TLC run `task-310` cancelled by user before completion; not verified `PASS`).
- **Deliverables Authored:**
  - `scripts/tla/raft.tla`
  - `scripts/tla/raft.cfg` (`Nodes = {n1, n2, n3}`, `MaxTerm = 2`, `MaxLogLen = 2`, `Clients = {c1}`, `MaxSeq = 1`, `Commands = {"cmd1"}`, `MaxCrashes = 1`, `StateConstraint == Cardinality(messages) <= 2`, `SYMMETRY Symmetry`)
  - `scripts/check_model.sh` (supports `--output <dir>`, runs negative-invariant check and main TLC check)
- **Tool Provenance ([evidence/formal/tool-provenance.txt](evidence/formal/tool-provenance.txt)):**
  - JDK: `openjdk version "25.0.5.0.3" 2026-10-24`
  - TLC: `tools/tla2tools.jar` (`TLC2 Version 2.19 of 08 August 2024`, SHA-256 `936a262061c914694dfd669a543be24573c45d5aa0ff20a8b96b23d01e050e88`)
- **Observed Partial Execution:**
  - Negative-invariant check (`DeliberateFalseInvariant`) exited `255` as expected.
  - Main bounded model check reached depth 34 (`143,044,162` states generated, `18,008,465` distinct states, `3,675,846` queued, 0 invariant violations observed) before being cancelled per user request.
  - Because the run was cancelled prior to completion, `raft-reviewer` and `raft-verifier` gates for Increment B were not executed and no `PASS` is claimed.
