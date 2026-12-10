//! Command-line argument definitions for the market-data CLI.
use clap::{Parser, Subcommand};
use std::path::PathBuf;

/// Top-level CLI arguments.
#[derive(Debug, Parser)]
#[command(name = "rromes", about = "Raft Replicated Sandbox Market Data CLI")]
pub struct CliArgs {
    /// The selected subcommand.
    #[command(subcommand)]
    pub command: MarketCommand,
}

/// Available subcommands.
#[derive(Debug, Subcommand)]
pub enum MarketCommand {
    /// List available symbols from local storage.
    List,
    /// Fetch historical aggregate stock bars
    Bars {
        /// Comma-separated ticker symbols (e.g., AAPL,MSFT)
        #[arg(short, long, default_value = "SPY")]
        symbols: String,

        /// Bar timeframe (e.g., 1Min, 5Min, 1Hour, 1Day)
        #[arg(short, long, default_value = "1Min")]
        timeframe: String,

        /// Start timestamp in RFC-3339 format
        #[arg(long, default_value = "2026-01-01")]
        start: Option<String>,

        /// End timestamp in RFC-3339 format
        #[arg(long, default_value = "2026-02-19")]
        end: Option<String>,

        /// Maximum data points to return
        #[arg(short, long, default_value_t = 10000)]
        limit: u32,

        /// Data feed (sip, iex, otc)
        #[arg(long, default_value = "sip")]
        feed: String,

        /// Sort direction (asc, desc)
        #[arg(long, default_value = "asc")]
        sort: String,

        /// Optional directory to save output as Parquet
        #[arg(long, default_value = "data/raw/bars")]
        parquet_output_dir: Option<PathBuf>,
    },

    /// Backfill and download historical trade data into CSV or partitioned Parquet
    Trades {
        /// Comma-separated symbols (e.g. SPY,AAPL)
        #[arg(long, default_value = "SPY")]
        symbols: String,

        /// Start timestamp in RFC-3339 format (defaults to 5 years ago if omitted)
        #[arg(long)]
        start: Option<String>,

        /// End timestamp in RFC-3339 format (defaults to current time if omitted)
        #[arg(long)]
        end: Option<String>,

        /// Stock feed (sip, iex, otc, boats)
        #[arg(long, default_value = "sip")]
        feed: String,

        /// Directory for CSV output
        #[arg(long, default_value = "data/raw/trades")]
        output_dir: PathBuf,

        /// Optional directory to partition into Parquet instead of monolithic CSV
        #[arg(long)]
        parquet_output_dir: Option<PathBuf>,

        /// Trades per page (1-10000)
        #[arg(long, default_value_t = 10000)]
        limit: usize,

        /// Requests per minute throttle
        #[arg(long, default_value_t = 150)]
        requests_per_minute: u32,
    },

    /// Backfill and download historical quotes data into CSV or partitioned Parquet
    Quotes {
        /// Comma-separated symbols. Defaults to ALPACA_SYMBOLS or standard list.
        #[arg(long, env = "ALPACA_SYMBOLS")]
        symbols: Option<String>,

        /// RFC-3339 start timestamp. Default: exactly five calendar years ago.
        #[arg(long)]
        start: Option<String>,

        /// RFC-3339 end timestamp. Default: current UTC time.
        #[arg(long)]
        end: Option<String>,

        /// Historical stock quote feed.
        #[arg(long, default_value = "sip", value_parser = ["sip", "iex", "boats", "otc"])]
        feed: String,

        /// ISO-4217 currency.
        #[arg(long, default_value = "USD")]
        currency: String,

        /// Optional Alpaca as-of date (YYYY-MM-DD) or "-" to disable mapping.
        #[arg(long, env = "ALPACA_ASOF")]
        asof: Option<String>,

        /// Directory for historical quote CSV output.
        #[arg(
            long,
            default_value = "data/raw/quotes",
            env = "HISTORICAL_QUOTES_OUTPUT_DIR"
        )]
        output_dir: PathBuf,

        /// Write atomic date-partitioned Parquet files here instead of monolithic CSV.
        #[arg(long)]
        parquet_output_dir: Option<PathBuf>,

        /// Quotes requested per page (1-10000).
        #[arg(long, default_value_t = 10000)]
        limit: usize,

        /// Proactive API throttle. Default: 150 requests/minute.
        #[arg(long, default_value_t = 150, env = "ALPACA_REQUESTS_PER_MINUTE")]
        requests_per_minute: u32,
    },

    /// Plot historical data for visualizations
    Plot {
        /// Stock Ticker to plot data for
        #[arg(long)]
        symbol: String,
        /// Primary input parquet file (or directory).
        #[arg(long, default_value = "data/raw/bars/SPY_bars.parquet")]
        input_file: PathBuf,
        /// Optional secondary input file (e.g. trades file for tape-walk overlay).
        #[arg(long)]
        secondary_file: Option<PathBuf>,
        /// Type of visualization: "bars", "quotes" (or "nbbo"), "trades" (or "volume-profile"), "tape-walk" (or "tape")
        #[arg(long, default_value = "bars", value_parser = ["bars", "quotes", "nbbo", "trades", "volume-profile", "tape-walk", "tape"])]
        data_type: String,
        /// Optional start time filter (e.g. "09:30:00" or ISO-8601).
        #[arg(long)]
        start_time: Option<String>,
        /// Optional end time filter (e.g. "09:35:00" or ISO-8601).
        #[arg(long)]
        end_time: Option<String>,
        /// Maximum points to sample/render for high-density plots.
        #[arg(long, default_value_t = 5000)]
        max_points: usize,
        /// Optional custom output PNG file path.
        #[arg(long)]
        output_file: Option<PathBuf>,
    },

    /// Start a single Raft cluster node runtime (`D-16`, `m06-t02`).
    Node {
        /// Path to cluster TOML configuration.
        #[arg(long, default_value = "config/cluster.toml")]
        cluster_config: PathBuf,
        /// Target cluster node ID (1, 2, or 3).
        #[arg(long)]
        node_id: u64,
        /// Monotonic incarnation counter for this process start.
        #[arg(long, default_value_t = 1)]
        incarnation: u64,
        /// Deterministic PRNG seed for election timers.
        #[arg(long, default_value_t = 1)]
        rng_seed: u64,
        /// Explicitly initialize a fresh node storage directory (refuses if already initialized).
        #[arg(long, default_value_t = false)]
        init_fresh: bool,
    },

    /// Run lockstep trace/bar replay with the integer 5/20 SMA strategy (`D-16`, `m06-t02`).
    Replay {
        /// Path to cluster TOML configuration.
        #[arg(long, default_value = "config/cluster.toml")]
        cluster_config: PathBuf,
        /// Path to market TOML configuration.
        #[arg(long, default_value = "config/market.toml")]
        market_config: PathBuf,
        /// Path to strategy TOML configuration.
        #[arg(long, default_value = "config/strategy.toml")]
        strategy_config: PathBuf,
        /// Optional verified trace manifest JSON file.
        #[arg(long)]
        manifest: Option<PathBuf>,
        /// Optional normalized trace JSONL file.
        #[arg(long)]
        trace: Option<PathBuf>,
        /// Optional maximum number of bars to replay from the Parquet dataset.
        #[arg(long)]
        max_bars: Option<usize>,
        /// Deterministic PRNG seed for client retry jitter.
        #[arg(long, default_value_t = 1)]
        rng_seed: u64,
    },

    /// Inspect node configuration, storage, or digest history (`D-16`, `m06-t02`).
    Inspect {
        /// Path to cluster TOML configuration.
        #[arg(long, default_value = "config/cluster.toml")]
        cluster_config: PathBuf,
        /// Target cluster node ID (1, 2, or 3).
        #[arg(long)]
        node_id: u64,
        /// Optional path to an append-only digest log file.
        #[arg(long)]
        digest_log: Option<PathBuf>,
        /// Starting 1-based log index to display.
        #[arg(long, default_value_t = 1)]
        from_index: u64,
        /// Maximum number of digest records to display.
        #[arg(long, default_value_t = 100)]
        count: usize,
    },
}
