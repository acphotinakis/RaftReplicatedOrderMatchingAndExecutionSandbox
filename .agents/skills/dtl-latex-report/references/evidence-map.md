# Raft Sandbox Claim-to-Artifact Evidence Map

When editing or citing numbers in `report/sections/*.tex`, trace every claim to its authoritative source artifact in this repository. Never fabricate benchmark metrics, extrapolate beyond the 3-node crash-recovery model, or omit platform qualifications.

> [!NOTE]
> The internal IDs below (`G1`–`G5`, `F01`–`F17`, `B1`–`B4`) are for **source traceability only**. In the report prose and tables, translate every item into **plain English** and never expose internal milestone/task codes (`m07-t01`, `m07-t02`, etc.) or opaque scenario IDs to the reader.

| Report Topic / Claim | Authoritative Source in Repo | Verified Metrics & Bounds to Preserve |
| :--- | :--- | :--- |
| **Pure Core & Determinism** | `AGENTS.md`, `docs/specs/architecture.md`, `src/raft/`, `src/execution/` | No `tokio`, async, sockets, filesystem, or wall-clock (`Utc::now()`, `SystemTime`) inside `src/raft/` or `src/execution/`. Election timers consume explicit `rng_seed: u64`. |
| **Integer-Only Accounting** | `AGENTS.md`, `docs/specs/execution-model.md`, `src/execution/` | Prices/cash in 64-bit integer ticks ($10^{-4}$ USD; 1 tick = \$0.0001); quantities in integer lots (1 share = 1 lot). No `f32`/`f64` in matching or portfolio state. |
| **Idempotency Contract (`G4`)** | `AGENTS.md`, `docs/report.md` §2 | Client requests carry `(client_id, request_sequence)` for replicated session-table deduplication. Provides **effectively-once logical execution** under well-behaved client retries, not network-level "exactly-once delivery". |
| **Consensus Safety (`G1`) & Parity (`G2`)** | `docs/report.md` §1–§3, `docs/milestones/m07-evaluation/tasks/m07-t01-campaign/evidence/correctness/campaign_manifest.json` | 16/16 non-snapshot scenarios `F01`–`F16` **PASS** (`seed = 42`). `check-digest-history` verifies contiguous per-incarnation index ranges and $\Delta D = 0$ (`term`, `d_log`, `d_state`, `component_digests`, `max_common_index = 4`). |
| **Snapshot Deferral (`F17`) & TLA+** | `docs/report.md` §3 | `F17` (Snapshot Installation / `InstallSnapshot` RPC / log compaction) is **DEFERRED** (out of MVP scope). `m04-t03` Increment B (TLA+/TLC model checking) is waived/deferred. |
| **Crash Durability Qualification (`G3`)** | `docs/report.md` §1–§2, `docs/specs/limitations.md` §4.3 | Protocol/recovery tests (`F02`, `F03`, `F05`, `F06`, `F13`, `F15`, `F16`) **PASS** on `Darwin 25.6.0` (`Apple M5 Pro`, `rustc 1.100.0`) using `F_FULLFSYNC`, but `durability_class = non-durable` (`g3_eligible: false`). Physical media durability requires Linux `fdatasync` + verified write-cache flushing. |
| **Performance Baselines (`B1`–`B4`)** | `docs/report.md` §4, `docs/milestones/m07-evaluation/tasks/m07-t02-benchmarks/evidence/performance/benchmark_summary.json` | Identical `W4`-style workload (`ops = 100`, `warmup = 20`, `repeats = 5`, `seed = 42`, 12 accounts, `1,000,000,000` ticks cash, `10,000` lots); all converge to `final_state_digest` `57af67cf6f805da61e845df2514e9f67778aca7fd89534bb644dda943b9fe5b2`: |
| — **B1 (`b1_apply_only`)** | `docs/report.md` §4 | No sync, no Raft. Target 5,000 ops/s: median **5,050.13 ops/s**, median intended p99 **2,167 ns (2.17 µs)** (`non-durable`). |
| — **B2 (`b2_apply_plus_wal`)** | `docs/report.md` §4 | `F_FULLFSYNC`, no Raft. Target 200 ops/s: median **200.83 ops/s**, median intended p99 **3,818,125 ns (3.82 ms)** (`non-durable` on macOS). |
| — **B3 (`b3_memory_only_cluster`)** | `docs/report.md` §4 | No sync, 3-Node Raft (loopback TCP). Target 500 ops/s: median **504.84 ops/s**, median intended p99 **158,291 ns (158.3 µs)** (`non-durable`). |
| — **B4 (`b4_durable_quorum_cluster`)** | `docs/report.md` §4 | `F_FULLFSYNC`, 3-Node Raft (loopback TCP). Target 100 ops/s: median **36.50 ops/s**, median intended p99 **1,735,925,833 ns (1.74 s, saturated)** (`non-durable` on macOS). |
| **Storage vs. Network Isolation** | `docs/report.md` §4 | Removing synchronous disk flushes (`B3` vs. `B4`) increases throughput by ~13.8× (`504.8` vs. `36.5` ops/s) and reduces p99 latency by ~10,966× (`158 µs` vs. `1.74 s`). |
| **Out-of-Scope / Uncollected Items** | `docs/report.md` §3, §5, `docs/specs/limitations.md` | No HFT/kernel-bypass claims; no `CancelOrder`/margin/fees/FIX; fixed 3-node membership (loss of 2 nodes halts progress, `F14`); Linux `perf` counters not collected (`unsupported_host_not_linux`). |
