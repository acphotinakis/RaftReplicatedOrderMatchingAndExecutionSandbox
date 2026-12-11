# Raft-Replicated Order Matching and Execution Sandbox

This Rust research sandbox investigates whether a fixed three-node Raft cluster can maintain identical order-matching and portfolio state through leader failure and recovery. It combines a deterministic execution state machine with a Raft core, persistent storage, a seeded fault simulator, and a three-process runtime. The project also includes historical market-data ingestion and plotting tools.

This is an experimental system, not a live trading platform. Tests and simulation explore specified failures but do not prove correctness for every execution.

## Getting started

Prerequisites: Rust and Cargo with edition 2024 support; Python 3 is also needed for the cluster script. Run commands from the repository root. Dependencies are specified in [Cargo.toml](Cargo.toml).

```bash
cargo build
cargo run --bin raft_replicated_order_matching_and_execution_sandbox -- --help
cargo test --test execution_matching
```

The CLI help lists market-data commands (`list`, `bars`, `trades`, `quotes`, and `plot`) and cluster commands (`node`, `replay`, and `inspect`). Add `--help` after a subcommand to see its options. For example:

```bash
cargo run --bin raft_replicated_order_matching_and_execution_sandbox -- replay --help
```

## Cluster and experiments

The cluster uses the node addresses, storage paths, and durability mode in [config/cluster.toml](config/cluster.toml) (`durable` vs. `memory-only`, `500–1,000 ms` election timeouts from `10–20` ticks at `50 ms`, and `evidence_mode` for per-index digest logging); [config/market.toml](config/market.toml) and [config/strategy.toml](config/strategy.toml) define the `SPY` instrument (`100`-tick / `$0.01` synthetic half-spread around bar prices) and the `5/20` SMA crossover (`10`-lot limit orders). Both [data/raw/bars/SPY_bars.parquet](data/raw/bars/SPY_bars.parquet) and pre-collected [results/](results) are included so replay, digest verification, and plotting run without Alpaca credentials. `node --init-fresh` initializes a new node storage directory and refuses an already initialized one. Preserve existing node state when restarting a cluster.

For a bounded local three-process startup and cleanup check, use a fresh temporary runtime directory:

```bash
bash scripts/run_cluster.sh --runtime-dir "$(mktemp -d)" --smoke
```

The script builds the main binary, allocates loopback ports, starts three nodes, and stops them on exit. It leaves the specified runtime directory and logs in place.

To run a live three-node historical replay and verify zero state divergence across nodes offline:

```bash
# Terminal 1: start a 3-node cluster
bash scripts/run_cluster.sh --runtime-dir runtime/demo --durability durable

# Terminal 2: replay 250 SPY bars once leader election completes (~2s)
cargo run --bin raft_replicated_order_matching_and_execution_sandbox -- replay \
  --cluster-config runtime/demo/cluster.toml --max-bars 250

# After Ctrl-C in Terminal 1, compare per-index replica digests
cargo run --bin check-digest-history -- \
  --input runtime/demo/node-1/digest-1.log \
          runtime/demo/node-2/digest-1.log \
          runtime/demo/node-3/digest-1.log \
  --output runtime/demo/digest-check.json
```

The following commands run the real-process failover suite, full fault campaign, controlled performance baselines, end-to-end experiment matrix, and bounded TLA+/TLC model check:

```bash
bash scripts/run_failover.sh --output ./output/failover
bash scripts/run_fault_campaign.sh --output ./output/correctness
bash scripts/run_benchmarks.sh --output ./output/performance
bash scripts/run_experiments.sh
bash scripts/check_model.sh --output ./output/tlc_formal
```

## Architecture and execution

A leader orders client requests and market events in the Raft log. A majority of the three nodes is required to commit entries; replicas apply committed entries in order to the same deterministic matching and portfolio state machine. Market events that affect execution follow the same log path as orders. The pure consensus and execution cores are separated from networking, persistence, and time-handling adapters; the seeded simulator exercises the cores under reproducible fault schedules.

The execution model uses limit orders with price-time priority, integer price ticks of $0.0001, and integer share lots. It tracks orders, fills, cash, positions, and reservations. Clients send one outstanding request at a time with sequential `request_sequence` numbers keyed by `(client_id, request_sequence)`; retrying with the same key and identical payload returns the cached result without double-execution, while sequence gaps or payload mismatches are rejected. Canonical digests allow comparison of replicas at the same applied log index.

The runtime persists Raft state and log entries in a checksummed write-ahead log (CRC32C). Under strict persist-then-send ordering, a leader synchronizes its own WAL before sending `AppendEntries` (one in-flight batch of up to 64 entries per peer, without pipelining, pre-vote, or check-quorum). Recovery truncates an incomplete trailing record and fails stop on mid-log corruption; restart restores `current_term`, `voted_for`, and the synchronized log, then rebuilds `commit_index` and in-memory execution state from the committed prefix. Acknowledgement depends on storage synchronization being honored. A stable communicating majority is needed for progress; a minority partition cannot safely commit new entries. Because membership is fixed, a wiped node cannot be replaced by a fresh blank node under the same identifier without risking quorum safety. The model assumes non-Byzantine crashes and communication faults, not malicious nodes or undetected storage corruption. The project's macOS runs are labelled non-durable for physical durability claims; Linux reference-host results also depend on the storage device honoring sync operations.

Verification spans complementary layers with distinct boundaries: bounded TLA+ checks the abstract protocol (not WAL serialization or socket I/O), the seeded simulator explores deterministic delivery and crash schedules, and canonical SHA-256 component digests (`book`, `orders`, `fills`, `accounts`, `sessions`, `market`) verify bit-for-bit replica parity at common applied indexes. Experiments compare application state at common applied indexes and exercise leader failure, partitions, retries, log repair, and restart. Performance baselines distinguish matching, persistence, and replication costs; results depend on the workload and host and should not be generalized to production trading. Snapshots, dynamic membership, live brokerage order routing, and production security are outside the current scope.

## Market data

The `bars`, `trades`, and `quotes` commands access Alpaca historical data and require credentials. Set `ALPACA_API_KEY` and `ALPACA_SECRET_KEY` in the environment or a local `.env` file; the CLI also accepts `APCA_API_KEY_ID` and `APCA_API_SECRET_KEY`. Keep credentials out of version control. Feed availability depends on the account. `list` and `plot` use local data; downloaded CSV and Parquet files are generated artifacts.

```bash
cargo run --bin raft_replicated_order_matching_and_execution_sandbox -- quotes --help
cargo run --bin raft_replicated_order_matching_and_execution_sandbox -- plot --help
```

To generate experiment charts from saved results (`results/baseline_2026-12-10/benchmarks` and `results/replay`) and market-data plots:

```bash
# Benchmark and replay scaling charts (runs with included results/)
cargo run --bin generate-figures -- \
  --benchmarks results/baseline_2026-12-10/benchmarks \
  --replay results/replay \
  --out results/figures

# Historical SPY bars plot (runs with included data/raw/bars/SPY_bars.parquet)
cargo run --bin raft_replicated_order_matching_and_execution_sandbox -- plot \
  --symbol SPY \
  --data-type bars \
  --input-file data/raw/bars/SPY_bars.parquet \
  --output-file results/figures/spy_bars.png

# Quote, trade, and tape-walk plots (require fetched data/parquet/ quote/trade files)
cargo run --bin raft_replicated_order_matching_and_execution_sandbox -- plot \
  --symbol SPY \
  --data-type quotes \
  --input-file data/parquet/quotes/symbol=SPY/date=2024-01-03/quotes.parquet \
  --start-time 09:30:00 --end-time 10:00:00 \
  --output-file results/figures/spy_quotes_nbbo.png

cargo run --bin raft_replicated_order_matching_and_execution_sandbox -- plot \
  --symbol SPY \
  --data-type trades \
  --input-file data/parquet/trades/symbol=SPY/date=2024-01-03/trades.parquet \
  --start-time 09:30:00 --end-time 10:00:00 \
  --output-file results/figures/spy_trades_profile.png

cargo run --bin raft_replicated_order_matching_and_execution_sandbox -- plot \
  --symbol SPY \
  --data-type tape-walk \
  --input-file data/parquet/quotes/symbol=SPY/date=2024-01-03/quotes.parquet \
  --secondary-file data/parquet/trades/symbol=SPY/date=2024-01-03/trades.parquet \
  --start-time 09:30:00 --end-time 09:35:00 \
  --output-file results/figures/spy_tape_walk.png

# Generate all experiment + market-data figures at once
bash scripts/generate_figures.sh
```

Market-data ingestion and plotting can use floating-point data. Replicated matching and accounting use integer prices and quantities. Exact tick normalization requires preserved decimal input; a floating-point value cannot recover precision already lost during ingestion.

## Development

```bash
cargo fmt --check
cargo check
cargo clippy --all-targets
cargo test --test execution_matching
```

Run `cargo test` for the full suite. Some integration tests bind loopback sockets and require permission to do so. The [Makefile](Makefile) also defines `make test-rust` for formatting, checking, linting, building, and testing, and `make submission` to package the report PDF, code, configs, dataset, and results into a submission archive.

## Repository guide

| Path | Contents |
| --- | --- |
| [src/raft](src/raft) and [src/execution](src/execution) | Consensus and deterministic matching/accounting cores. |
| [src/storage](src/storage), [src/node](src/node), and [src/transport](src/transport) | WAL and recovery, node runtime, and network transport. |
| [src/simulator](src/simulator), [src/replay](src/replay), and [src/strategy](src/strategy) | Fault simulation, replay driver, and SMA strategy. |
| [src/market](src/market) and [src/plots](src/plots) | Historical data ingestion, storage, and charts. |
| [config](config) and [data/raw/bars/SPY_bars.parquet](data/raw/bars/SPY_bars.parquet) | Cluster, market, and strategy TOML configs and historical SPY bar dataset. |
| [tests](tests), [scripts](scripts), and [tools](tools) | Integration tests, cluster/experiment scripts, TLA+ spec, and `tla2tools.jar`. |
| [results](results) | Collected correctness manifests, benchmarks, replay logs, TLC logs, and figures. |
| [report](report) | Research report PDF. |


## Raft Design