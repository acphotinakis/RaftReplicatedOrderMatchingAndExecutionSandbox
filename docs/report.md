# Scientific Evaluation Report: Replicated Deterministic Order Matching via Raft

**Project:** Raft Replicated Order Matching & Execution Sandbox (`rromes`)  
**Revision:** `03da5a3` (plus `m07-t01..t03` evaluation artifacts)  
**Environment:** `Darwin 25.6.0` (`aarch64`, `Apple M5 Pro`, `rustc 1.100.0`)

---

## 1. Executive Summary

This report evaluates whether a fixed 3-node Raft consensus cluster coupled with a deterministic Central Limit Order Book (CLOB) and integer-only portfolio state machine preserves identical committed order, fill, and portfolio state ($\Delta D = 0$) across replicas during leader failure and recovery (`experiments.md` §1).

Within the fixed 3-node crash-recovery failure model (`limitations.md` §1):
- **Safety, Determinism, Recovery, Idempotency, and Conditional Liveness (`G1`, `G2`, `G4`, `G5`)** are established by the `m07-t01` correctness campaign covering scenarios `F01–F16` (`PASS`), verified offline at every common applied index by `check-digest-history`.
- **Physical Crash Durability (`G3`)** is **not claimed on macOS** (`Darwin 25.6.0`, `durability_class: non-durable`, `g3_eligible: false`). While `F03`, `F05`, `F06`, `F13`, `F15`, and `F16` pass their protocol and recovery assertions using `F_FULLFSYNC`, physical media durability certification requires a Linux reference host using `fdatasync` with verified drive write-cache flushing (`limitations.md` §4.3).
- **Performance Isolation (`B1–B4`)** confirms that synchronous storage flushing (`F_FULLFSYNC`) dominates end-to-end commit latency over loopback TCP replication (`B1` p99 = `2.17 µs` at `5050 ops/s` vs. `B3` memory-only Raft p99 = `158.3 µs` at `504.8 ops/s` vs. `B2` WAL p99 = `3.82 ms` at `200.8 ops/s` vs. `B4` durable quorum Raft `36.5 ops/s`, saturated at 100 ops/s target).

---

## 2. Guarantee Traceability (`G1`–`G5`)

| Guarantee | Definition | Certifying Campaign & Scenarios | Status & Platform Qualification |
|---|---|---|---|
| **G1 (Consensus Safety)** | At most one leader per term; committed prefixes never diverge (`R1`–`R7`). | `m07-t01` (`evidence/correctness/campaign_manifest.json`): `F01`, `F04`, `F05`, `F08` (`m03-t02`), `F09` (`m03-t01`), `F10` (`m04-t02`), `F12` (`m03-t02`), `F14` (`m04-t02`), `F15` (`m06-t03`). | **PASS** (16/16 non-snapshot scenarios `PASS`; `F17` `DEFERRED`). |
| **G2 (Deterministic State Parity)** | Identical canonical state digests ($\Delta D = 0$) across all active/recovered replicas at every common applied index. | `m07-t01` (`F01`, `F11`, `F15`) + `m07-t02` (`B1`–`B4` all converge to `57af67cf6f805da61e845df2514e9f67778aca7fd89534bb644dda943b9fe5b2`) + `check-digest-history`. | **PASS** ($\Delta D = 0$ at every common index). |
| **G3 (Crash Durability)** | Acknowledged commands survive subsequent node crashes without silent loss. | `m07-t01` (`F02`, `F03`, `F05`, `F06`, `F13`, `F15`, `F16`) + `m05-t02`/`m05-t03` (`NodeStorage`). | **Platform-qualified:** Protocol/recovery assertions **PASS** on `Darwin 25.6.0`, but `durability_class = non-durable` (`g3_eligible = false`) on non-Linux hosts (`limitations.md` §4.3). |
| **G4 (Effectively-Once Logical Execution)** | Client retries with identical `(client_id, request_sequence)` and payload never double-execute or double-deduct cash/position. | `m07-t01` (`F02`, `F03`, `F04`, `F05`, `F06`, `F07`, owner `m06-t03` / `m05-t03`). | **PASS** (under well-behaved client retry assumptions; **not** network-level "exactly-once delivery"). |
| **G5 (Conditional Liveness)** | Eventual leader election and commit progress when a majority communicates with working storage (`LIVE-01`). | `m07-t01` (`F01`, `F11`, `F14` quorum-loss halt, `F15`). | **PASS** (within partial-synchrony assumptions of `raft-design.md` §12). |

---

## 3. Correctness Campaign Results (`m07-t01`)

Evidence source: `docs/milestones/m07-evaluation/tasks/m07-t01-campaign/evidence/correctness/campaign_manifest.json` (`seed = 42`).

- **Core (`tests/raft_election.rs`, `tests/raft_replication.rs`):** `F08`, `F09`, `F12` — **PASS** (`non-durable`, `g3_eligible: false`).
- **Simulation (`tests/cluster_simulation.rs`):** `F10`, `F14` — **PASS** (`non-durable`, `g3_eligible: false`).
- **Files (`scripts/test_storage_crashes.sh`, `tests/raft_recovery.rs`):** `F03`, `F13`, `F16` — **PASS** (`non-durable` on `Darwin 25.6.0`).
- **Process (`scripts/run_failover.sh`, `tests/end_to_end.rs`):** `F01`, `F02`, `F04`, `F05`, `F06`, `F07`, `F11`, `F15` — **PASS** (`non-durable` on `Darwin 25.6.0`).
- **Offline Common-Index Digest Check (`check-digest-history`):** Verified contiguous per-incarnation index ranges and bit-for-bit equality of `term`, `d_log`, `d_state`, and `component_digests` at every common index (`digest_history_check.json`: `PASS`, `max_common_index = 4`). Adverse fixtures in `tests/fixtures/digest_history/` confirm detection of missing internal indexes, term/log mismatches, component mismatches, and equal final hashes hiding earlier divergence.

### Explicit Deferred / Unrun Items

1. **`F17` (Snapshot Installation & Recovery):** **DEFERRED** (out of MVP scope; no log compaction or `InstallSnapshot` RPC).
2. **`m04-t03` Increment B (TLA+ / TLC Formal Model Checking):** Explicitly waived/deferred as non-blocking for `m06`/`m07` entry (`m06-t01-runtime/REPORT.md`).
3. **Linux `perf` Hardware Counters:** Not collected (`perf_counters.available = false`, `reason: "unsupported_host_not_linux"`).

---

## 4. Controlled Performance Baselines (`m07-t02`)

Evidence source: `docs/milestones/m07-evaluation/tasks/m07-t02-benchmarks/evidence/performance/benchmark_summary.json` (`ops = 100`, `warmup = 20`, `repeats = 5`, `seed = 42`).

All four baselines executed the identical `W4`-style workload (`workload_sha256: 85912bed...`, `genesis_sha256: f1538ffb...`, 12 accounts with `1,000,000,000` ticks cash and `10,000` lots position) and converged to the identical `final_state_digest` (`57af67cf...`):

| Baseline | Mode | Sync | Consensus | Target Rate (ops/s) | Median Throughput (ops/s) | Median Intended p99 Latency | Durability Class |
|---|---|---|---|---:|---:|---:|---|
| **B1** | `b1_apply_only` | No | No | 5,000 | 5,050.13 | 2,167 ns (2.17 µs) | `non-durable` |
| **B2** | `b2_apply_plus_wal` | `F_FULLFSYNC` | No | 200 | 200.83 | 3,818,125 ns (3.82 ms) | `non-durable` (macOS) |
| **B3** | `b3_memory_only_cluster` | No | 3-Node Raft (TCP) | 500 | 504.84 | 158,291 ns (158.3 µs) | `non-durable` |
| **B4** | `b4_durable_quorum_cluster` | `F_FULLFSYNC` | 3-Node Raft (TCP) | 100 | 36.50 | 1,735,925,833 ns (1.74 s, saturated) | `non-durable` (macOS) |

**Key Observation:** Removing synchronous disk flushes (`B3` vs. `B4`) increases throughput by ~13.8× (`504.8` vs. `36.5` ops/s) and reduces p99 latency by ~10,966× (`158 µs` vs. `1.74 s` under saturation). Under open-loop arrival at `100 ops/s`, `B4` saturates because sequential `F_FULLFSYNC` quorum persistence cannot sustain 10 ms inter-arrival times, exposing unbounded queue growth in intended-arrival latency (`t_ack - t_scheduled`).

---

## 5. Model Bounds and Financial Realism Limits

Per `limitations.md` §2–§4, this evaluation does **not** establish:
- **No HFT / Ultra-Low-Latency Claims:** The system is a synchronous-flush consensus sandbox, not an HFT matching engine; zero-copy, kernel-bypass, and sub-microsecond network claims are out of scope.
- **No "Exactly-Once Delivery" Claim:** Across an unreliable network, `G4` provides **effectively-once logical execution** via idempotency keys `(client_id, request_sequence)`, assuming well-behaved clients that retry identical payloads (`limitations.md` §4.2).
- **Fixed 3-Node Membership & No Snapshots:** Loss of 2 nodes halts progress (`F14`); WALs grow without compaction (`F17` deferred).
- **Simplified Market Microstructure:** Integer ticks ($10^{-4}$ USD) and lots with no `CancelOrder`, no margin/shorting, no fees, and no live exchange/FIX connectivity.
- **Single-Host Loopback & macOS Controls:** Measurements reflect loopback TCP with unpinned CPUs and uncontrolled frequency scaling on `Apple M5 Pro`.
