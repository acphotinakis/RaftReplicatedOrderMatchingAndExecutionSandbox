//! CLI configuration and presentation for market-data commands.

use chrono::{DateTime, Utc};
use rromes::{
    args::MarketCommand,
    common::{ClusterConfig, DurabilityMode, MarketConfig, StrategyConfig},
    market::{
        alpaca::models::StockBarsQuery,
        alpaca::{
            AlpacaClient, AsyncAlpacaClient,
            config::{AlpacaConfig, Credentials},
        },
        download::{
            config::{DownloadConfig, QuoteDownloadConfig},
            quotes::HistoricalQuoteDownloader,
            trades::HistoricalTradeDownloader,
        },
        trace::TraceManifest,
    },
    node::{NodeOwner, NodeOwnerConfig, NodeRuntime, digest_history::DigestSink},
    plots::{
        plot_bars::PlotBars, plot_quotes::PlotQuotes, plot_tape::PlotTape, plot_trades::PlotTrades,
    },
    raft::{HardState, RaftConfig, ReplicationCore},
    storage::{NodeStorage, memory::MemoryStorage, wal::WalConfig},
    strategy::SmaCrossover,
    transport::{PeerTransport, TransportConfig, wire::WireLimits},
    utils::{five_years_ago, parse_iso_datetime},
};
use std::{collections::BTreeMap, error::Error, path::Path, time::Duration};

const DEFAULT_SYMBOLS: &str = "AAPL,MSFT,NVDA,AMZN,GOOGL,META,TSLA,AMD,SPY,QQQ";

fn credentials() -> Result<Credentials, Box<dyn Error>> {
    let key = std::env::var("ALPACA_API_KEY").or_else(|_| std::env::var("APCA_API_KEY_ID"))?;
    let secret =
        std::env::var("ALPACA_SECRET_KEY").or_else(|_| std::env::var("APCA_API_SECRET_KEY"))?;
    Ok(Credentials::new(&key, &secret)?)
}

fn symbols(raw: &str) -> Result<Vec<String>, Box<dyn Error>> {
    let symbols: Vec<_> = raw
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_uppercase)
        .collect();
    if symbols.is_empty() {
        return Err("at least one symbol is required".into());
    }
    Ok(symbols)
}

fn range(
    start: Option<String>,
    end: Option<String>,
) -> Result<(DateTime<Utc>, DateTime<Utc>), Box<dyn Error>> {
    let now = Utc::now();
    let start = start
        .as_deref()
        .map(parse_iso_datetime)
        .transpose()?
        .unwrap_or_else(|| five_years_ago(now));
    let end = end
        .as_deref()
        .map(parse_iso_datetime)
        .transpose()?
        .unwrap_or(now);
    if start >= end {
        return Err("--start must be before --end".into());
    }
    Ok((start, end))
}

fn client(requests_per_minute: u32) -> Result<AlpacaClient, Box<dyn Error>> {
    Ok(AlpacaClient::new(
        credentials()?,
        AlpacaConfig {
            timeout: Duration::from_secs(60),
            max_attempts: 8,
            requests_per_minute,
            ..AlpacaConfig::default()
        },
    )?)
}

pub fn run(command: MarketCommand) -> Result<(), Box<dyn Error>> {
    match command {
        MarketCommand::Bars {
            symbols,
            timeframe,
            start,
            end,
            limit,
            feed,
            sort,
            parquet_output_dir,
        } => {
            let symbol_list = self::symbols(&symbols)?;
            let query = StockBarsQuery {
                symbols: symbol_list.join(","),
                timeframe,
                start,
                end,
                limit,
                feed,
                sort,
                ..StockBarsQuery::default()
            };
            let rt = tokio::runtime::Runtime::new()?;
            rt.block_on(async {
                let client = AsyncAlpacaClient::new(credentials()?, AlpacaConfig::default())?;
                let response = rromes::fetch_stock_bars(&client, &query).await?;

                if let Some(parquet_dir) = parquet_output_dir {
                    for (symbol, bars) in &response.bars {
                        if bars.is_empty() {
                            continue;
                        }
                        let batch = rromes::market::storage::bars_to_record_batch(bars)?;
                        let out_path = parquet_dir.join(format!("{symbol}_bars.parquet"));
                        rromes::market::storage::save_parquet(&batch, &out_path)?;
                        println!(
                            "Saved {} bars for {symbol} to {}",
                            bars.len(),
                            out_path.display()
                        );
                    }
                } else {
                    println!("{}", serde_json::to_string_pretty(&response)?);
                }
                Ok::<(), Box<dyn Error>>(())
            })?;
        }
        MarketCommand::Trades {
            symbols,
            start,
            end,
            feed,
            output_dir,
            parquet_output_dir,
            limit,
            requests_per_minute,
        } => {
            let symbols = self::symbols(&symbols)?;
            let (start, end) = range(start, end)?;
            let downloader = HistoricalTradeDownloader::new(
                client(requests_per_minute)?,
                DownloadConfig {
                    output_dir,
                    parquet_output_dir,
                    feed,
                    limit,
                },
            )?;
            for symbol in symbols {
                let count = downloader.download_symbol(&symbol, start, end)?;
                println!("{symbol}: {count} trades downloaded");
            }
        }
        MarketCommand::Quotes {
            symbols,
            start,
            end,
            feed,
            currency,
            asof,
            output_dir,
            parquet_output_dir,
            limit,
            requests_per_minute,
        } => {
            let symbols = self::symbols(symbols.as_deref().unwrap_or(DEFAULT_SYMBOLS))?;
            let (start, end) = range(start, end)?;
            let downloader = HistoricalQuoteDownloader::new(
                client(requests_per_minute)?,
                QuoteDownloadConfig {
                    common: DownloadConfig {
                        output_dir,
                        parquet_output_dir,
                        feed,
                        limit,
                    },
                    currency,
                    asof,
                },
            )?;
            for symbol in symbols {
                let count = downloader.download_symbol(&symbol, start, end)?;
                println!("{symbol}: {count} quotes downloaded");
            }
        }
        MarketCommand::Plot {
            symbol,
            input_file,
            secondary_file,
            data_type,
            start_time,
            end_time,
            max_points,
            output_file,
        } => match data_type.to_lowercase().as_str() {
            "bars" => {
                let plot_bars = PlotBars::new(symbol, input_file, data_type)?;
                plot_bars.plot_bars()?;
            }
            "quotes" | "nbbo" => {
                let plot_quotes = PlotQuotes::new(
                    symbol,
                    input_file,
                    output_file,
                    start_time,
                    end_time,
                    max_points,
                )?;
                plot_quotes.plot_quotes()?;
            }
            "trades" | "volume-profile" => {
                let plot_trades = PlotTrades::new(
                    symbol,
                    input_file,
                    output_file,
                    start_time,
                    end_time,
                    max_points,
                )?;
                plot_trades.plot_trades()?;
            }
            "tape-walk" | "tape" => {
                let plot_tape = PlotTape::new(
                    symbol,
                    input_file,
                    secondary_file,
                    output_file,
                    start_time,
                    end_time,
                    max_points,
                )?;
                plot_tape.plot_tape()?;
            }
            other => {
                return Err(format!("Unsupported plot data type: {other}").into());
            }
        },
        MarketCommand::List => println!("Market data commands: bars, quotes, trades"),
        MarketCommand::Node {
            cluster_config,
            node_id,
            incarnation,
            rng_seed,
            init_fresh,
        } => {
            let cfg = ClusterConfig::from_toml_file(&cluster_config)?;
            let node_cfg = cfg
                .node(node_id)
                .ok_or_else(|| {
                    format!("unknown node_id {node_id} in {}", cluster_config.display())
                })?
                .clone();
            let members = cfg.member_ids()?;
            let mut peers = BTreeMap::new();
            for n in &cfg.nodes {
                if n.id != node_id {
                    peers.insert(n.id, n.parsed_peer_addr()?);
                }
            }
            let listen_addr = node_cfg.parsed_peer_addr()?;
            let limits = WireLimits {
                max_frame_bytes: cfg.max_frame_bytes,
                ..WireLimits::default()
            };
            let rt = tokio::runtime::Runtime::new()?;
            rt.block_on(async move {
                let transport = PeerTransport::bind(TransportConfig {
                    local_id: node_id,
                    listen_addr,
                    peers,
                    limits,
                    max_inbound_queue: cfg.max_inbound_queue,
                    max_outbound_queue: cfg.max_outbound_queue,
                })
                .await?;
                let sink_path =
                    Path::new(&node_cfg.data_dir).join(format!("digest-{incarnation}.log"));
                let owner_cfg = NodeOwnerConfig {
                    node_id,
                    incarnation,
                    members,
                };
                let tick = Duration::from_millis(cfg.tick_interval_ms);
                match cfg.durability_mode {
                    DurabilityMode::Durable => {
                        let data_path = Path::new(&node_cfg.data_dir);
                        let storage = if init_fresh {
                            let parent = data_path.parent().unwrap_or_else(|| Path::new("."));
                            std::fs::create_dir_all(parent)?;
                            let name = data_path
                                .file_name()
                                .and_then(|s| s.to_str())
                                .ok_or("invalid node data_dir")?;
                            NodeStorage::init_fresh_os(parent, name, WalConfig::default())?
                        } else {
                            NodeStorage::open_os(data_path, WalConfig::default())?
                        };
                        let sink = DigestSink::with_file_sink(
                            node_id,
                            incarnation,
                            cfg.max_digest_history,
                            cfg.evidence_mode,
                            sink_path,
                        )?;
                        let core = ReplicationCore::new(
                            RaftConfig { node_id, rng_seed },
                            members,
                            storage.hard_state(),
                            storage.entries().to_vec(),
                            0,
                            cfg.election_timeout_min_ticks,
                            cfg.election_timeout_max_ticks,
                        )?;
                        let owner =
                            NodeOwner::new(owner_cfg, core.into_coordinator(), storage, sink);
                        let runtime = NodeRuntime::spawn(owner, transport, tick);
                        println!(
                            "Node {node_id} started (durability={}, peer_addr={listen_addr})",
                            cfg.durability_mode.durability_class()
                        );
                        tokio::signal::ctrl_c().await?;
                        runtime.shutdown().await?;
                    }
                    DurabilityMode::MemoryOnly => {
                        let sink = DigestSink::with_file_sink(
                            node_id,
                            incarnation,
                            cfg.max_digest_history,
                            cfg.evidence_mode,
                            sink_path,
                        )?;
                        let core = ReplicationCore::new(
                            RaftConfig { node_id, rng_seed },
                            members,
                            HardState {
                                current_term: 0,
                                voted_for: None,
                            },
                            Vec::new(),
                            0,
                            cfg.election_timeout_min_ticks,
                            cfg.election_timeout_max_ticks,
                        )?;
                        let owner = NodeOwner::new(
                            owner_cfg,
                            core.into_coordinator(),
                            MemoryStorage::new(),
                            sink,
                        );
                        let runtime = NodeRuntime::spawn(owner, transport, tick);
                        println!(
                            "Node {node_id} started (durability={}, peer_addr={listen_addr})",
                            cfg.durability_mode.durability_class()
                        );
                        tokio::signal::ctrl_c().await?;
                        runtime.shutdown().await?;
                    }
                }
                Ok::<(), Box<dyn Error>>(())
            })?;
        }
        MarketCommand::Replay {
            cluster_config,
            market_config,
            strategy_config,
            manifest,
            trace,
            rng_seed: _,
        } => {
            let cluster_cfg = ClusterConfig::from_toml_file(&cluster_config)?;
            let market_cfg = MarketConfig::from_toml_file(&market_config)?;
            let strategy_cfg = StrategyConfig::from_toml_file(&strategy_config)?;
            let _strategy = SmaCrossover::from_config(&strategy_cfg)?;
            if let (Some(manifest_path), Some(trace_path)) = (manifest, trace) {
                let manifest_bytes = std::fs::read(&manifest_path)?;
                let trace_bytes = std::fs::read(&trace_path)?;
                let parsed: TraceManifest = serde_json::from_slice(&manifest_bytes)?;
                let verified = parsed.verify(&trace_bytes)?;
                println!(
                    "Verified trace {} ({} payloads, symbol={}) for cluster durability={}",
                    parsed.trace_id,
                    verified.payloads().len(),
                    market_cfg.symbol,
                    cluster_cfg.durability_mode.durability_class()
                );
            } else {
                println!(
                    "Replay configuration ready: symbol={}, sma={}/{}, qty={}, durability={}",
                    market_cfg.symbol,
                    strategy_cfg.short_window,
                    strategy_cfg.long_window,
                    strategy_cfg.order_qty_lots,
                    cluster_cfg.durability_mode.durability_class()
                );
            }
        }
        MarketCommand::Inspect {
            cluster_config,
            node_id,
            digest_log,
            from_index,
            count,
        } => {
            let cluster_cfg = ClusterConfig::from_toml_file(&cluster_config)?;
            let node_cfg = cluster_cfg
                .node(node_id)
                .ok_or_else(|| format!("unknown node_id {node_id}"))?;
            let log_path =
                digest_log.unwrap_or_else(|| Path::new(&node_cfg.data_dir).join("digest-1.log"));
            if log_path.exists() {
                let content = std::fs::read_to_string(&log_path)?;
                let lines: Vec<&str> = content
                    .lines()
                    .skip(from_index.saturating_sub(1) as usize)
                    .take(count)
                    .collect();
                for line in lines {
                    println!("{line}");
                }
            } else {
                println!(
                    "Node {node_id} configured (peer_addr={}, client_addr={}, data_dir={}, digest_log={}: not present)",
                    node_cfg.peer_addr,
                    node_cfg.client_addr,
                    node_cfg.data_dir,
                    log_path.display()
                );
            }
        }
    }
    Ok(())
}
