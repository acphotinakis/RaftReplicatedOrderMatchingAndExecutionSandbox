# Evidence for presentation_slides.pptx

This audit follows the six slides in [the PowerPoint](presentation_slides.pptx). The package contains two embedded figures and no native speaker-note slides. Repeated claims point to the same experiments. Section numbers, figure numbers, diagram step numbers and page numbers are navigation labels.

## Slide 1 — Title and attribution

The author, institution and email on slide 6 match the [report author block](report/Photinakis_Andrew_Report.tex#L76). CSCI 652, Fall 2026, the custom project label and December 14, 2026 are presentation metadata. The presentation date is distinct from the December 10 experiment date in the [campaign manifest](results/baseline_2026-12-10/correctness/campaign_manifest.json). The project title describes the implementation in [Raft](src/raft/) and [execution](src/execution/).

## Slide 2 — Research question and project overview

| Claim | Evidence and scope |
|---|---|
| Three fixed nodes communicate over TCP and can recover from a checksummed write-ahead log (WAL). | [Cluster configuration](config/cluster.toml) lists three loopback peers. [Node driver](src/node/mod.rs), [wire format](src/transport/wire.rs), [WAL](src/storage/wal.rs) and [recovery tests](tests/storage_crashes.rs) implement and exercise the path. Memory-only mode bypasses disk synchronization. |
| A lost response can cause a client to retry a buy. | The retry-after-apply case in the [design](report/sections/02_algorithms_and_design.tex) and [process tests](tests/end_to_end.rs) exercises the hazard. Buying twice is the motivating counterexample. The tested implementation returned the cached result. |
| Clocks, floats and unordered ties can cause divergence. | This is a design rationale. A host-dependent input or inconsistent tie order can change the result. The deck's categorical “diverge” is too strong. The [book](src/execution/book.rs), [integer types](src/common/types.rs) and [determinism tests](tests/execution_determinism.rs) show the measures actually used. |
| Identical fills, balances and retry outcomes; “prove” identical state prefixes. | The question is about replicas after applying the **same committed prefix**. A follower can lag. Equal canonical digests at checked indexes and a bounded abstract model support the claim under tested conditions. Neither is an unbounded proof about the Rust implementation. See slides 4–5. |
| Pure Rust cores, edition 2024; Tokio runtime, atomic hard state, CRC32C WAL, 5/20 SMA replay. | [Cargo manifest](Cargo.toml), [driver](src/node/mod.rs), [hard state](src/storage/hard_state.rs), [WAL](src/storage/wal.rs), [strategy settings](config/strategy.toml) and [SMA implementation](src/strategy/sma_crossover.rs). “Durable runtime” describes the sync protocol. Physical-media durability is unverified. |
| 16/16 scenarios, 20,668 common indexes, zero digest differences, 129.3 million model states, controlled benchmarks. | These come from four distinct evidence sets detailed under slide 5. The 20,668 count is per largest replay; the model count is distinct abstract states. |

## Slide 3 — Architecture, consensus and storage

| Claim or number | Primary evidence and qualification |
|---|---|
| Replay client, driver, Raft core, execution core and per-index evidence; a seeded simulator drives the cores. | [Replay driver](src/replay/driver.rs), [node driver](src/node/mod.rs), [simulation cluster](src/simulator/cluster.rs), [simulation tests](tests/cluster_simulation.rs) and [history writer](src/node/digest_history.rs). Digest history is an evidence-mode feature. |
| Zero async, socket, filesystem or wall-clock calls inside the cores. | [Raft sources](src/raft/) and [execution sources](src/execution/) express transitions and effects. The [Tokio ticker](src/node/mod.rs#L621) supplies ticks. Raft **does** have a [logical election timer](src/raft/timer.rs). The literal “all timers out” on slide 6 needs that qualification. |
| Market quotes, trades and orders enter exclusively through the committed log. | [Command types](src/execution/command.rs), [replication/apply path](src/raft/replication.rs) and [execution state](src/execution/state.rs). More precisely, the replicated cluster **applies** commands from the committed log. Clients submit them before commit. Execution-only benchmarks directly exercise the engine. |
| Fixed three-member election, seeded timeouts, distinct votes. | [Members and vote set](src/raft/election.rs#L49), [inclusive seeded countdown](src/raft/timer.rs), [settings](config/cluster.toml). 10–20 ticks × 50 ms = 500–1,000 ms nominal timeout. This is a configuration, not a measured failover time. |
| One outstanding append per follower, up to 64 entries per RPC, reply correlation and backtracking using the follower's last index. | [Append construction](src/raft/replication.rs#L150) and [replication tests](tests/raft_replication.rs). The leader's new batch defaults to 64. This is distinct from the transport decoder's maximum accepted frame contents. |
| Majority replication of a current-term entry, post-election no-op and persist-before-send. | [Leadership no-op](src/raft/replication.rs#L216), [commit tests](tests/raft_commit.rs), [effect coordinator](src/raft/effects.rs) and [design](report/sections/02_algorithms_and_design.tex). A majority is two of three. Synchronized mode waits for storage before dependent sends. |
| Atomic update of term and vote, CRC32C on length-framed WAL records, incomplete-tail truncation, refusal on corrupt complete records. | [Hard-state write](src/storage/hard_state.rs), [WAL format](src/storage/wal.rs), [recovery](src/storage/recovery.rs), [format tests](tests/wal_format.rs) and [crash tests](tests/storage_crashes.rs). The hard-state path syncs the temporary file, renames it and syncs its parent. Detection of mid-log corruption stops startup. |
| Restart restores term, vote and log, clears volatile state and rebuilds the book. | [Raft recovery tests](tests/raft_recovery.rs), [process tests](tests/end_to_end.rs) and [design](report/sections/02_algorithms_and_design.tex). Application replay follows reestablished commitment. |

## Slide 4 — Execution and retry semantics

| Claim | Evidence and scope |
|---|---|
| Six-step failover diagram | [Design and retry sequence diagram](report/sections/02_algorithms_and_design.tex), [process tests](tests/end_to_end.rs) and [session table](src/execution/sessions.rs). The original leader commits **and applies** the order before failing to reply. The client retries the same ID, sequence **and payload**. On apply, the replacement returns the cached outcome. The sequence depicts one failure schedule. |
| Ordered effects, storage-token matching, reply after application while leadership remains valid | [Persistence validation](src/raft/effects.rs#L297), [applied-reply validation](src/raft/effects.rs#L372) and [leader-term check](src/raft/replication.rs#L456). |
| Price-time priority, descending bids, ascending asks, ties by committed index and ordinal | [Order book](src/execution/book.rs), [matching tests](tests/execution_matching.rs) and [design](report/sections/02_algorithms_and_design.tex). These rules give replicas the same priority decision. |
| 64-bit integer prices and cash; $0.0001 per tick; one share per lot; no floating point or host clocks in matching | [Scale and integer types](src/common/types.rs), [portfolio](src/execution/portfolio.rs) and [accounting tests](tests/execution_accounting.rs). The claim concerns matching and accounting. |
| Two-phase apply and 5/20 SMA bar replay | [Validation](src/execution/validation.rs), [application state](src/execution/state.rs) and [design](report/sections/02_algorithms_and_design.tex) describe planning checked changes before mutation. The separate [strategy](src/strategy/sma_crossover.rs) compares short and long windows configured at [5 and 20 bars](config/strategy.toml). |
| Reject stale sequences, gaps and reused sequences with different payloads; matching retry returns cached outcome | [Session logic](src/execution/sessions.rs), [command hashing](src/execution/command.rs#L590) and [apply path](src/execution/state.rs). The client has one logical request outstanding. Rejections at the sequence gate leave the session unchanged. A fresh request rejected later by application validation can still consume its sequence and cache its outcome. |
| SHA-256 per-index log, state, book, fills, accounts and sessions digests | [Hash primitive](src/common/types.rs#L116), [state/component digests](src/execution/digest.rs#L242), [prefix digest](src/execution/digest.rs#L403), [history writer](src/node/digest_history.rs) and [offline checker](scripts/check_digest_history.rs). A retried request can add a log entry even when it causes no second economic mutation. “Identical state across retries” should specify matching replica state **at common applied indexes** and one economic effect. |

## Slide 5 — Recorded experimental results

**Fault campaign.** The [baseline manifest](results/baseline_2026-12-10/correctness/campaign_manifest.json) records F01–F16 and each scenario's evidence class, driver and verdict. The [collected evidence directory](results/baseline_2026-12-10/correctness/) contains the underlying group outputs.

| Layer | Slide count | What the evidence exercises |
|---|---:|---|
| Core | 3/3 | Stale leader reintegration, stale candidate rejection, conflicting suffix repair. |
| Simulation | 2/2 | Convergence under unreliable delivery and no new commits without a quorum. |
| Files | 3/3 | Crash between append and sync, incomplete-tail recovery, refusal of mid-log corruption. |
| Processes | 8/8 | Clean reference, four leader-crash points, lost response, follower catch-up and full restart. |
| Total | 16/16 | Includes the clean reference. Scenario verdicts inherit their evidence group's status. |

**Model check.** The [TLC 2.19 log](results/tlc_formal/tlc-check.log) reports 129,334,539 distinct states (129.3M rounded), depth 69, queue empty, zero detected errors. It generated 1,319,267,747 states including duplicates. The [model configuration](scripts/tla/raft.cfg) names the checked invariants and bounds: three nodes, at most two terms and two log entries, one client and command, one crash. The [model](scripts/tla/raft.tla) constrains in-flight messages. The [negative control](results/tlc_formal/tlc-negative.log) detects an invariant violation. The result applies to that bounded model.

**Benchmarks and Figure 1.** Each recording specifies workload seed 42, five repeats, 20 warm-up and 100 measured operations per repeat. Offered and achieved rates are operations per second. Intended p99 runs from scheduled arrival to outcome; service p99 starts at actual issue. The displayed statistics are medians of repeat statistics. The table below reads the recorded medians and recomputes median service p99 from individual repeats.

| Configuration and raw file | Offered/s | Achieved/s | Intended p99 | Service p99 (µs) |
|---|---:|---:|---:|---:|
| [Execution only](results/baseline_2026-12-10/benchmarks/b1.json) | 5,000 | 5,050.14 | 1.46 µs | 1.417 |
| [Execution + synced WAL](results/baseline_2026-12-10/benchmarks/b2.json) | 200 | 200.80 | 4.02 ms | 4,017.500 |
| [Memory-only Raft](results/baseline_2026-12-10/benchmarks/b3.json) | 500 | 504.76 | 223.54 µs | 223.542 |
| [Raft + synced WAL](results/baseline_2026-12-10/benchmarks/b4.json) | 100 | 33.21 | 2.00 s | 39,021.041 |

B4 gives 39.021041 ms median service p99, displayed as 39.02 ms or 39.0 ms. Its intended p99 is 1.997174292 s, displayed as 2.00 s. The B4 provenance identifies Apple M5 Pro, Darwin and F_FULLFSYNC. Runs used loopback and different offered rates. The result shows B4 fell behind at 100/s. It does not isolate the causal cost of the flush primitive or establish a saturation threshold. Figure 1 is byte-for-byte the [report latency plot](report/figures/benchmark_p99_latency.png). The [plotting code](scripts/generate_figures.rs#L273) supplies the logarithmic presentation, individual repeats and reported intervals.

**Historical replay and Figure 2.** The ten checker reports all return PASS with empty violations. Each link in the two mode columns opens the timing log, followed by its corresponding digest report. Elapsed seconds below come from the logs. Each size/mode pair ran once.

| Bars | Memory-only elapsed (s) | Synced elapsed (s) | Common indexes per mode |
|---:|---:|---:|---:|
| 250 | [0.12](results/replay/memory_only_bars250.log) ([check](results/replay/memory_only_bars250_digest_check.json)) | [16.38](results/replay/durable_bars250.log) ([check](results/replay/durable_bars250_digest_check.json)) | 520 |
| 1,000 | [1.15](results/replay/memory_only_bars1000.log) ([check](results/replay/memory_only_bars1000_digest_check.json)) | [65.30](results/replay/durable_bars1000.log) ([check](results/replay/durable_bars1000_digest_check.json)) | 2,071 |
| 2,500 | [11.25](results/replay/memory_only_bars2500.log) ([check](results/replay/memory_only_bars2500_digest_check.json)) | [168.36](results/replay/durable_bars2500.log) ([check](results/replay/durable_bars2500_digest_check.json)) | 5,171 |
| 5,000 | [85.68](results/replay/memory_only_bars5000.log) ([check](results/replay/memory_only_bars5000_digest_check.json)) | [417.13](results/replay/durable_bars5000.log) ([check](results/replay/durable_bars5000_digest_check.json)) | 10,350 |
| 10,000 | [759.96](results/replay/memory_only_bars10000.log) ([check](results/replay/memory_only_bars10000_digest_check.json)) | [1325.75](results/replay/durable_bars10000.log) ([check](results/replay/durable_bars10000_digest_check.json)) | 20,668 |

Only the 10,000-bar run in each mode checked 20,668 common indexes. At that size, 759.96 s rounds to 760 s and 1,325.75 s to 1,326 s. Figure 2 is byte-for-byte the [report replay plot](report/figures/replay_scaling.png). Its [generator](scripts/generate_figures.rs#L425) reads the logs; effective throughput counts initialization, applied events and applied orders per elapsed second. These elapsed times include client work and waiting. They measure end-to-end replay.

## Slide 6 — Interpretation, limitations and completion

- **Seeds 42, 7 and 99.** Compare the [baseline](results/baseline_2026-12-10/correctness/campaign_manifest.json), [seed 7](results/seed_sensitivity/seed_7/campaign_manifest.json) and [seed 99](results/seed_sensitivity/seed_99/campaign_manifest.json) manifests. All record 16 passes. The [results section](report/sections/03_results.tex) explains that the simulator uses its own seed and the Rust storage tests do not consume the exported crash seed. These labels do not establish 48 independent fault schedules.
- **“All 16 fault scenarios ... passed with ΔD = 0.”** The campaign's [standalone digest check](results/baseline_2026-12-10/correctness/digest_history_check.json) compares four common indexes in a bundled fixture. Process scenarios check their own invariants. The ten live replay digest reports above separately establish zero observed mismatches. Present those as distinct findings.
- **504.76 versus 33.21 ops/s and 223.5 µs versus 39.0 ms.** Both throughput numbers match B3 and B4. The first latency is **intended** p99; the second is **service** p99. For a consistent definition, B3 and B4 intended p99 were 223.54 µs and 2.00 s at 500/s and 100/s offered, respectively. The isolated “synced WAL” label on this slide means **Raft + synced WAL**. Local synced WAL is B2.
- **Challenges.** B4's queueing observation is supported by its five repeats. Persist-before-send is supported by the implementation. The run did not independently vary F_FULLFSYNC, transport and load. “Required canonical request digests” describes this implementation's choice; the evidence establishes that its session table prevents repeated economic execution in the tested cases. For core purity, use “no wall-clock timers” as on slide 3.
- **Completed and deferred work.** Slides 2–5 link the implemented consensus, WAL, matching engine, ledger, SMA replay, digest checker and model check. The [conclusion](report/sections/06_conclusion.tex) documents the single-instrument, fixed-membership, loopback scope, fail-stop handling of corruption, deferred compaction/snapshots and dynamic membership, and planned Linux fdatasync durability validation and matched-rate sweep. “Non-durable” is the run's certification classification. It does not establish that writes were lost.
- **Live cluster demo.** This is an agenda item. The [cluster launcher](scripts/run_cluster.sh) and [manual](report/sections/05_manual.tex) support a demonstration. The deck does not establish that one took place.

The measurements above come from saved experiment artifacts. The baseline records a dirty working tree at commit 3128cf5. Current source links explain implementation behavior; the manifest and benchmark JSON are the provenance for the historical measurements.
