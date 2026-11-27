# m04-t01 Independent Review Record

- **Task:** `m04-t01` — Build seeded simulator and memory adapters
- **Reviewer:** `raft-reviewer`
- **Verdict:** `READY`
- **Findings:** 0 Critical, 0 High, 0 Medium, 2 Low (informational notes)

## Summary

The `m04-t01` implementation satisfies the task contract (`TASK.md`, `PLAN.md`), architectural guardrails (`architecture.md` §7–8, `experiments.md` §7.1, `m00 ADR`), and purity constraints:

- `src/simulator/mod.rs`: `EventScheduler<E>` uses `(time, sequence)` keys in `BTreeMap<(u64, u64), E>` for deterministic priority and stable FIFO tie-breaking, rejects past-time scheduling and clock overflow, and reuses `crate::common::DeterministicRng` (SplitMix64).
- `src/simulator/network.rs`: `SimulatedNetwork` models integer ppm drop/duplicate probabilities, bounded jitter reordering, and directional asymmetric partitions replaying identically from the seeded PRNG.
- `src/simulator/storage.rs`: `SimulatedStorage` separates `written` and `synced` images, models `DropUnsynced` and `Seeded` crash outcomes (unsynced loss, intact survival, or torn trailing suffix), truncates torn tails on `recover()`, and separately flags `inject_corruption` (`StorageError::Corrupted`) without filesystem I/O.
- `src/simulator/observer.rs`: `GlobalObserver` consumes `crate::common::DigestRecord`, retains per-node/per-incarnation applied histories, rejects missing digest indexes, intra-incarnation regressions, same-index/different-term mismatches, and `D_log`/`D_state`/component digest mismatches, and checks Raft (`R1`–`R11`) and application (`A1`–`A8`) invariants.
- `tests/simulator_replay.rs`: 8 substantive integration tests exercise all required adverse fixtures and invariant checks.

## Low Informational Notes

1. **Pre-existing Clippy warnings outside task scope:** `cargo clippy --all-targets` reports 28 pre-existing warnings in `src/market/download/checkpoint.rs` and `src/plots/` (`collapsible_if`, `needless_borrows_for_generic_args`), with 0 warnings in `src/simulator/` and `tests/simulator_replay.rs`.
2. **Scope boundary on durability:** `SimulatedStorage` models ADR WAL crash/sync semantics in memory only; physical `fsync` durability (G3) remains out of scope for simulation and is not claimed here.
