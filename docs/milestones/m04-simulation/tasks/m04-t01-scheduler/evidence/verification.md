# m04-t01 Independent Verification Report

- **Task:** `m04-t01` — Build seeded simulator and memory adapters
- **Verifier:** `raft-verifier`
- **Base HEAD:** `5323a2abad85b3b8c9b9c5d9b3791769ad9a3603` (plus working-tree changes)
- **Final Verdict:** `PASS`

## Verification Table

| Gate / Check | Command | Exit Code | Result | Evidence |
| --- | --- | --- | --- | --- |
| Git revision | `git rev-parse HEAD` | 0 | `5323a2abad85b3b8c9b9c5d9b3791769ad9a3603` | [revision.txt](revision.txt) |
| Working tree status | `git status -s` | 0 | Scoped changes in `src/lib.rs`, `src/simulator/`, `tests/simulator_replay.rs`, and `m04-t01` docs | [status.txt](status.txt) |
| Source hashes | `shasum -a 256 src/simulator/*.rs src/lib.rs tests/simulator_replay.rs` | 0 | 6 file SHA-256 digests recorded | [source-sha256.txt](source-sha256.txt) |
| Formatting | `cargo fmt --check` | 0 | Clean (no diff) | [fmt.txt](fmt.txt) |
| Compilation | `cargo check` | 0 | Clean (`Finished dev profile`) | [check.txt](check.txt) |
| Linting | `cargo clippy --all-targets` | 0 | 0 warnings in `src/simulator/` and `tests/simulator_replay.rs`; 28 pre-existing warnings in `src/market/` and `src/plots/` | [clippy.txt](clippy.txt) |
| Test listing | `cargo test --test simulator_replay -- --list` | 0 | 8 tests listed (`>= 4` required) | [list.txt](list.txt) |
| Integration suite | `cargo test --test simulator_replay` | 0 | `8 passed; 0 failed; 0 ignored; 0 measured` | [simulator_replay.txt](simulator_replay.txt) |
| Purity scan | `grep -rnE "tokio\|std::fs\|std::net\|TcpListener\|TcpStream\|SystemTime\|Utc::now\|Instant\|rand::" src/raft/ src/execution/ src/simulator/` | 1 | `CLEAN (exit 1)` — zero forbidden I/O, wall-clock, or non-seeded RNG imports | [required-purity.txt](required-purity.txt) |
| Independent review | `raft-reviewer` gate | — | `READY` (0 Critical/High/Medium, 2 Low informational notes) | [review.md](review.md) |

## Invariant & Exit Criteria Verification

- **Deterministic scheduling (`src/simulator/mod.rs`):** `EventScheduler<E>` orders by `(time, sequence)` for stable FIFO tie-breaking at equal timestamps and rejects past-time scheduling and clock overflow. Covered by `stable_event_tie_breaking_and_past_schedule_rejection`.
- **Seeded network & partitions (`src/simulator/network.rs`):** Drops, duplicates, jitter reordering, and directional asymmetric partitions replay identically from `DeterministicRng` seed. Covered by `seeded_network_faults_and_asymmetric_partitions_replay_identically`.
- **Modeled storage crash semantics (`src/simulator/storage.rs`):** Synced writes survive crash; unsynced writes follow explicit `CrashPolicy` (lost, intact, or torn trailing suffix truncated on `recover()`); separately labeled corruption refuses startup (`StorageError::Corrupted`). Covered by `storage_crash_preserves_synced_bytes_and_models_unsynced_and_corruption`.
- **Global invariant observer (`src/simulator/observer.rs`):** Consumes `DigestRecord`, retains per-node/per-incarnation applied histories, rejects missing digest indexes, same-index/different-term mismatches, and intentional log/state mismatches, and enforces Raft (`R1`–`R11`) and application (`A1`–`A8`) invariants. Covered by the 5 observer tests in `tests/simulator_replay.rs`.

## Scope Boundaries

- **Non-durable simulation:** `SimulatedStorage` is an in-memory behavioral model of WAL sync/crash/torn-tail/corruption semantics per `architecture.md` §8.3 and the `m00` ADR.
- **No physical G3 claim:** Simulation establishes deterministic replay, safety/economic invariant checking, and modeled crash behavior (traceable to G1, G2, G4, G5); it does not establish physical disk/OS `fsync` durability (G3).
- **No source modifications:** Verifier made zero edits to `src/`, `tests/`, or `Cargo.toml`.
