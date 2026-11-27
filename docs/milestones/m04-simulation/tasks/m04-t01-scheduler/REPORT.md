# m04-t01 Execution Report

- **Task:** `m04-t01` — Build seeded simulator and memory adapters
- **Base HEAD:** `5323a2abad85b3b8c9b9c5d9b3791769ad9a3603` (plus working-tree changes)
- **Status:** Verified (PASS)

## Summary of Changes

1. **`src/simulator/mod.rs`**:
   - Implemented `EventScheduler<E>` backed by `BTreeMap<(u64, u64), E>` for deterministic `(time, sequence)` priority ordering with stable FIFO tie-breaking at equal timestamps.
   - Reuses `crate::common::DeterministicRng` (frozen SplitMix64 from `m00-t03`/`m03-t01`) as the sole randomness source.
   - Rejects past-time scheduling (`SchedulerError::PastSchedule`) and clock overflow (`SchedulerError::TimeOverflow`), and provides `reproduction_hint`.
2. **`src/simulator/network.rs`**:
   - Implemented `SimulatedNetwork` with `NetworkConfig` (parts-per-million integer probabilities `0..=1_000_000`, `base_delay`, `max_jitter`), `NetworkStats`, and directional `BTreeSet<(u64, u64)>` asymmetric partitions.
   - Models packet drops, duplicates, jitter-induced reordering, and asymmetric partitions replaying identically from the seeded PRNG.
3. **`src/simulator/storage.rs`**:
   - Implemented `SimulatedStorage` with separate `written` and `synced` `StorageImage`s (`Option<HardState>`, `Vec<LogEntry>`), `PersistBatch` application, `sync(PersistToken)`, `CrashPolicy::{DropUnsynced, Seeded}` (unsynced loss, intact survival, or torn trailing suffix), `recover()` torn-tail truncation, and separately labeled `inject_corruption` (`StorageError::Corrupted`) that refuses startup.
   - Zero filesystem I/O in pure cores or simulated storage.
4. **`src/simulator/observer.rs`**:
   - Implemented `GlobalObserver` consuming `crate::common::DigestRecord`, retaining per-node/per-incarnation applied-index histories, rejecting missing digest indexes, intra-incarnation regressions, same-index/different-term mismatches, and `D_log`/`D_state`/component digest mismatches across nodes.
   - Checks Raft safety invariants `R1`–`R11` and application/portfolio/session invariants `A1`–`A8` (`check_app_invariants`) where relevant state is supplied.
5. **`src/lib.rs`**:
   - Exported `pub mod simulator;`.
6. **`tests/simulator_replay.rs`**:
   - Added 8 integration tests covering stable event tie-breaking and past-schedule rejection, seeded network fault/partition replay, storage crash/torn-tail/corruption semantics, missing digest indexes, same-index/different-term, intentional log/state mismatches, `R1`–`R11`, and `A1`–`A8`.

## Deviations from Plan

- `Cargo.toml`: Left unchanged because all required functionality uses `std` and existing crate dependencies (`thiserror`, `sha2`, `common::DeterministicRng`), satisfying "Cargo.toml changes are allowed only for the simulator's explicitly needed dependency/features."

## Validation Commands & Observed Outputs

- `cargo fmt --check`: exit `0`
- `cargo check`: exit `0`
- `cargo clippy --test simulator_replay`: exit `0` (28 pre-existing warnings in `src/market/` and `src/plots/`, 0 warnings in `src/simulator/` and `tests/simulator_replay.rs`)
- `cargo test --test simulator_replay -- --list`: exit `0`, 8 named tests listed (`>= 4` required)
- `cargo test --test simulator_replay`: exit `0`, `8 passed; 0 failed; 0 ignored`

## Checklist Progress

- 5 of 5 checklist items in `PLAN.md` completed (`raft-reviewer` `READY`, `raft-verifier` `PASS`; see `evidence/verification.md` and `evidence/review.md`).
