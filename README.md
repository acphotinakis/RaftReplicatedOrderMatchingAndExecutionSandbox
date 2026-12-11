# Raft-Replicated Order Matching and Execution Sandbox

This Rust research sandbox investigates whether a fixed three-node Raft cluster can maintain identical order-matching and portfolio state through leader failure and recovery. It combines a deterministic execution state machine with a Raft core, persistent storage, a seeded fault simulator, and a three-process runtime. The project also includes historical market-data ingestion and plotting tools.

This is an experimental system, not a live trading platform. Agreement, recovery, and durability depend on the fault model and storage assumptions described in the [limitations](docs/specs/limitations.md); tests and simulation do not prove correctness for every execution.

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

The cluster uses the node addresses, storage paths, and durability mode in [config/cluster.toml](config/cluster.toml); [config/market.toml](config/market.toml) and [config/strategy.toml](config/strategy.toml) define replay and strategy settings. `node --init-fresh` initializes a new node storage directory and refuses an already initialized one. Preserve existing node state when restarting a cluster.

For a bounded local three-process startup and cleanup check, use a fresh temporary runtime directory:

```bash
bash scripts/run_cluster.sh --runtime-dir "$(mktemp -d)" --smoke
```

The script builds the main binary, allocates loopback ports, starts three nodes, and stops them on exit. It leaves the specified runtime directory and logs in place. See the [demo guide](docs/demo.md) for digest-history checks, fault campaigns, benchmarks, and artifact verification. The macOS runs in that guide are labelled non-durable for the physical durability claim; the Linux reference host and storage assumptions matter.

The implementation uses integer ticks and lots, ordered application of committed commands, client request deduplication, and canonical state digests. Its simulator exercises seeded fault schedules; the runtime and WAL exercise additional process and storage behavior. Snapshots, dynamic membership, live brokerage order routing, and production security are outside the current scope. See the [architecture](docs/specs/architecture.md), [Raft design](docs/specs/raft-design.md), [execution model](docs/specs/execution-model.md), and [experiments](docs/specs/experiments.md) for contracts and evidence boundaries.

## Market data

The `bars`, `trades`, and `quotes` commands access Alpaca historical data and require credentials. Set `ALPACA_API_KEY` and `ALPACA_SECRET_KEY` in the environment or a local `.env` file; the CLI also accepts `APCA_API_KEY_ID` and `APCA_API_SECRET_KEY`. Keep credentials out of version control. Feed availability depends on the account. `list` and `plot` use local data; downloaded CSV and Parquet files are generated artifacts.

```bash
cargo run --bin raft_replicated_order_matching_and_execution_sandbox -- quotes --help
cargo run --bin raft_replicated_order_matching_and_execution_sandbox -- plot --help
```

Market-data ingestion and plotting can use floating-point data. Replicated matching and accounting use integer prices and quantities; see the [limitations](docs/specs/limitations.md) for the raw-price normalization boundary.

## Development

```bash
cargo fmt --check
cargo check
cargo clippy --all-targets
cargo test --test execution_matching
```

Run `cargo test` for the full suite. Some integration tests bind loopback sockets and require permission to do so. The [Makefile](Makefile) also defines `make test-rust` for formatting, checking, linting, building, and testing.

## Repository guide

| Path | Contents |
| --- | --- |
| [src/raft](src/raft) and [src/execution](src/execution) | Consensus and deterministic matching/accounting cores. |
| [src/storage](src/storage), [src/node](src/node), and [src/transport](src/transport) | WAL and recovery, node runtime, and network transport. |
| [src/simulator](src/simulator), [src/replay](src/replay), and [src/strategy](src/strategy) | Fault simulation, replay driver, and SMA strategy. |
| [src/market](src/market) and [src/plots](src/plots) | Historical data ingestion, storage, and charts. |
| [tests](tests) and [scripts](scripts) | Integration tests, cluster scripts, experiments, and tooling. |
| [docs](docs) and [report](report) | Specifications, milestones, research sources, and report material. |

The [documentation index](docs/README.md) is the entry point for detailed project material. The [historical research overview](docs/archive/research-overview.md) preserves the original source map, terminology, and research questions; its implementation plans are historical rather than current status.
