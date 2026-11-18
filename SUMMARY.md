# Comprehensive Overview: Raft-Replicated Order Matching and Execution Sandbox

This project is a systems research sandbox and coursework artifact developed for **CSCI 652 (Distributed Systems)**. It investigates the intersection of distributed consensus algorithms and quantitative trading infrastructure in modern Rust (2024 edition).

---

## 1. Executive Summary & Core Research Question

In distributed consensus (such as Raft or Paxos), replicas agree on a **replicated, ordered log of entries**. However, log agreement alone does **not** guarantee that stateful applications running on top will maintain identical observable state across replicas, especially under leader crashes, re-elections, delayed packets, retries, and log repair.

The central research question stated in [docs/archive/project-charter.md](file:///Users/acphotinakis/dev/raft_replicated_order_matching_and_execution_sandbox/docs/archive/project-charter.md) and [docs/specs/architecture.md](file:///Users/acphotinakis/dev/raft_replicated_order_matching_and_execution_sandbox/docs/specs/architecture.md) is:

> **"Can replicated-log agreement preserve identical committed order, fill, and portfolio state after leader failure?"**

To answer this, the sandbox couples a **fixed 3-node Raft consensus cluster** to a **pure, deterministic matching and portfolio state machine** driven by bounded historical market data (e.g., SPY quotes/trades/bars from Alpaca).

---

## 2. Theoretical Foundation & Guarantees

The design reconciles foundational distributed systems literature (cataloged in [ `docs/research/` ](file:///Users/acphotinakis/dev/raft_replicated_order_matching_and_execution_sandbox/docs/research/)):
* **Ongaro & Ousterhout (2014) & Ongaro's Doctoral Thesis**: Canonical Raft consensus, Figure 2 RPC rules, commitment restrictions, leader no-ops, and client deduplication sessions.
* **Fred B. Schneider (1990)**: *The State Machine Approach* (RSM) — deterministic commands, order, stability, and crash-recovery semantics.
* **Jon Gjengset (2016)**: *Students' Guide to Raft* — edge cases, election timer reset semantics, log backtracking, and persistence boundaries.

### Target System Guarantees ( `G1` – `G5` ):

* **`G1` Log Agreement:** No two nodes apply different entries at the same index.
* **`G2` Deterministic Application:** Applying the same committed prefix through index $i$ on any replica yields identical SHA-256 canonical component digests ($\Delta D = 0$).
* **`G3` Durability of Acknowledged Requests:** Requests acknowledged by the leader are durably persisted on disk (WAL + hard state) and never lost across leader failovers.
* **`G4` Effectively-Once Logical Execution:** Replicated client session tracking `(client_id, request_sequence)` ensures retries return cached outcomes without duplicate execution.
* **`G5` Conditional Liveness:** Forward progress and leader election are guaranteed as long as a communicating majority (2 of 3 nodes) is available with round-trip latency below the randomized election timeout.

---

## 3. System Architecture: Pure Cores vs. Effect Adapters

The architecture strictly separates **pure, side-effect-free deterministic state machines** from **effectful, asynchronous I/O adapters**:

```mermaid
flowchart TB
    subgraph MarketIngestion["Market Ingestion Pipeline (Implemented)"]
        Alpaca["Alpaca Historical API"] --> Downloader["Downloaders (Quotes, Trades, Bars)"]
        Downloader --> Storage["Storage Engine (CSV & Partitioned Parquet)"]
        Storage --> Plots["Visualization Engine (Plotters)"]
        Storage --> Trace["Normalized Immutable JSONL Trace"]
    end

    subgraph Cluster["3-Node Raft Cluster (Designed / Scaffolded)"]
        subgraph Leader["Leader Node"]
            DriverL["Node Driver"]
            RaftL["Raft Core (Pure)"]
            AppL["Application Core (Pure CLOB / Portfolio)"]
            WALL[("WAL + Hard State")]
            DriverL <--> RaftL
            DriverL <--> AppL
            DriverL <--> WALL
        end

        subgraph Follower1["Follower Node 1"]
            DriverF1["Node Driver"]
            RaftF1["Raft Core (Pure)"]
            AppF1["Application Core (Pure)"]
            WALF1[("WAL + Hard State")]
            DriverF1 <--> RaftF1
            DriverF1 <--> AppF1
            DriverF1 <--> WALF1
        end

        subgraph Follower2["Follower Node 2"]
            DriverF2["Node Driver"]
            RaftF2["Raft Core (Pure)"]
            AppF2["Application Core (Pure)"]
            WALF2[("WAL + Hard State")]
            DriverF2 <--> RaftF2
            DriverF2 <--> AppF2
            DriverF2 <--> WALF2
        end

        RaftL <-->|"AppendEntries / RequestVote"| RaftF1
        RaftL <-->|"AppendEntries / RequestVote"| RaftF2
    end

    Trace -->|"Committed Market Events & Orders"| DriverL
    AppL -.->|"SHA-256 Digest Validation"| Validation["Validation & Experiment Harness"]
    AppF1 -.->|"SHA-256 Digest Validation"| Validation
    AppF2 -.->|"SHA-256 Digest Validation"| Validation
```

### Architectural Principles:

1. **Purity of State Machines:** `RaftCore.step()` and `AppState.apply()` never perform disk or network I/O, never read wall-clock time (`Utc::now()`), never access thread scheduling or non-deterministic iteration, and never use floating-point types.
2. **All State-Changing Events Enter the Log:** Market quotes and trades do not bypass Raft; they enter the log as committed `MarketEvent` entries so all replicas observe identical market inputs in the exact same sequence.
3. **Fixed Arithmetic Units:** Prices and cash use integer scale ($10^{-4}$ USD, 1 tick = $0.0001) and integer lot quantities (1 share = 1 lot) to eliminate floating-point divergence across CPU platforms.

---

## 4. Repository & Directory Structure Breakdown

```
.
├── Cargo.toml / Cargo.lock   # Dependencies: tokio, reqwest, parquet, arrow, plotters, clap, serde, csv
├── README.md                 # Primary research document, taxonomy, bibliography, glossary, and open challenges
├── config/                   # Cluster, market, and strategy configuration stubs
│   ├── cluster.toml          # 3-node topology, ports, and timer boundaries (300-600ms timeouts)
│   ├── market.toml           # Symbol selection and data parameters
│   └── strategy.toml         # SMA crossover parameters
├── data/                     # Data lake directory
│   ├── raw/                  # Raw Alpaca downloads, state checkpoints, and bar Parquet files
│   └── parquet/              # Partitioned Parquet datasets (SPY quotes & trades) + generated PNGs
├── runtime/                  # Local runtime state per node (node-1, node-2, node-3 WAL & hard state)
├── results/                  # Output directory for experimental runs, metrics, and validation logs
├── scripts/                  # Shell scripts for orchestration (start_cluster, stop_cluster, fetch_spy, run_experiment)
├── docs/                     # Architectural, research, and scoping specifications
│   ├── architecture.md       # Canonical vocabulary, guarantees G1-G5, and decision register D-01-D-16
│   ├── raft-design.md        # Figure 2 Raft protocol specification, state transitions, and WAL persistence rules
│   ├── execution-model.md    # Request envelope, order book, deterministic matching, portfolio math, digests
│   ├── experiments.md        # Research questions RQ1-RQ6, failure test matrix, baselines, and benchmarks
│   ├── limitations.md        # Explicit non-goals (non-BFT, no HFT, no dynamic membership) and analytical limits
│   ├── alpaca_apis/          # Alpaca Historical API documentation, sample JSON payloads, and test scripts
│   ├── research/             # Academic literature papers (PDFs and Markdown notes)
│   └── scoping/              # MVP architecture, starter interface blueprints, and exploratory notes
├── src/                      # Source codebase
│   ├── main.rs / cli.rs      # Main binary entry point and CLI command handler (clap parser)
│   ├── args.rs               # CLI arguments for bars, trades, quotes, and plot subcommands
│   ├── lib.rs                # Public crate root exporting market data and plotting modules
│   ├── utils.rs              # RFC-3339 datetime parsing, UTC normalization, and window generation utilities
│   ├── market/               # [IMPLEMENTED] Historical Market Data Subsystem (~2,450 lines)
│   │   ├── alpaca/           # HTTP client, token bucket rate limiter, exponential retry backoff, data models
│   │   ├── download/         # Historical quote/trade downloaders, daily sliding windows, crash-safe checkpointing
│   │   ├── storage/          # Monolithic CSV builder & partitioned Parquet writer via Apache Arrow & Parquet
│   │   └── replay.rs         # Deterministic replay stub
│   ├── plots/                # [IMPLEMENTED] Market Data Visualization Subsystem (~1,600 lines)
│   │   ├── plot_bars.rs      # Candlestick / volume charts
│   │   ├── plot_quotes.rs    # NBBO bid/ask spreads & order imbalance charts
│   │   ├── plot_trades.rs    # Volume profile & execution price distribution charts
│   │   └── plot_tape.rs      # High-density tick-level tape-walk overlay (quotes + trades)
│   ├── raft/                 # [SCAFFOLDED] Custom 3-Node Raft Consensus Engine
│   │   └── (node, election, replication, log, rpc, transport, storage, timer)
│   ├── execution/            # [SCAFFOLDED] Deterministic Execution & Order Matching Engine
│   │   └── (command, validation, faults, metrics)
│   ├── strategy/             # [SCAFFOLDED] Quantitative Strategy Engine (SMA crossover)
│   └── common/               # [SCAFFOLDED] Shared configuration and error definitions
└── tests/                    # Integration and unit tests
    ├── market_download.rs    # Integration test for checkpointed download & duplicate prevention
    └── (raft_election, raft_replication, raft_recovery, execution_determinism, end_to_end) # Test stubs
```

---

## 5. Current Implementation Status vs. Roadmap

| Subsystem | Components | Status | Details |
|---|---|---|---|
| **Market Data Ingestion** | `src/market/alpaca` , `src/market/download` | **Complete & Tested** | Full integration with Alpaca Market API v2; token bucket rate-limiting (150 req/min); exponential backoff with `Retry-After` ; crash-safe checkpointing ( `Checkpoint` ) ensuring idempotent downloads. |
| **Market Data Storage** | `src/market/storage` | **Complete & Tested** | Monolithic CSV assembly and Apache Arrow/Parquet storage engines with partitioned daily directory structure ( `symbol=SPY/date=YYYY-MM-DD/` ). |
| **Visualization & Analytics** | `src/plots` | **Complete** | High-performance Plotters-based visualizer for OHLCV bars, NBBO quote spreads, volume profiles, and tape-walk overlays. |
| **CLI & Tooling** | `src/cli.rs` , `src/args.rs` | **Complete** | CLI commands ( `bars` , `trades` , `quotes` , `plot` , `list` ) exposed via `cargo run -- <command>` . |
| **Raft Protocol Core** | `src/raft/*` | **Scaffolded (Fully Designed)** | Algorithmic specification fully detailed in `docs/specs/raft-design.md` ; module stubs in place awaiting pure state machine implementation. |
| **Execution & Matching** | `src/execution/*` | **Scaffolded (Fully Designed)** | Envelope format, integer tick matching, deduplication, and SHA-256 state hashing specified in `docs/specs/execution-model.md` . |
| **Strategy & Replay Driver** | `src/strategy/*` , `src/market/replay.rs` | **Scaffolded** | 5/20 SMA crossover strategy and lockstep event pump specified; modules stubbed. |
| **Fault & Experiment Harness** | `tests/*` , `scripts/*` | **Scaffolded** | 10 failure injection scenarios, baselines `B1` – `B4` , and digest verification harness designed in `docs/specs/experiments.md` . |

---

## 6. Summary Takeaway

This project represents a **rigorously specified distributed systems experiment**:
1. The **data ingestion, storage, and visualization foundation is fully operational and production-tested**, already having downloaded and partitioned real-world SPY trade/quote/bar datasets into Parquet files with generated diagnostic charts.
2. The **Raft consensus engine, deterministic matching core, and failure-injection harness have complete, mathematically precise specifications** across the documentation suite, ready to be implemented against the existing skeleton and acceptance criteria.
