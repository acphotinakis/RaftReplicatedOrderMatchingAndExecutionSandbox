//! CLI configuration and presentation for market-data commands.

use arrow::array::{Array, Float64Array, TimestampNanosecondArray, UInt64Array};
use chrono::{DateTime, Utc};
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
use rromes::{
    args::MarketCommand,
    client::ClientReply,
    common::{ClusterConfig, CommandError, DurabilityMode, MarketConfig, Outcome, StrategyConfig},
    execution::{book::BookResult, sessions::ApplyResponse, validation::ApplyError},
    market::{
        alpaca::models::StockBarsQuery,
        alpaca::{
            AlpacaClient, AsyncAlpacaClient,
            config::{AlpacaConfig, Credentials},
        },
        bar_adapter::ClosedBar,
        download::{
            config::{DownloadConfig, QuoteDownloadConfig},
            quotes::HistoricalQuoteDownloader,
            trades::HistoricalTradeDownloader,
        },
        trace::TraceManifest,
    },
    node::{NodeClientHandle, NodeOwner, NodeOwnerConfig, NodeRuntime, digest_history::DigestSink},
    plots::{
        plot_bars::PlotBars, plot_quotes::PlotQuotes, plot_tape::PlotTape, plot_trades::PlotTrades,
    },
    raft::{HardState, RaftConfig, ReplicationCore, Reply},
    replay::{ClusterSubmitter, LockstepReplayDriver},
    storage::{NodeStorage, memory::MemoryStorage, wal::WalConfig},
    strategy::SmaCrossover,
    transport::{PeerTransport, TransportConfig, wire::WireLimits},
    utils::{five_years_ago, parse_iso_datetime},
};
use std::{
    collections::BTreeMap,
    error::Error,
    fs::File,
    io::{Read, Write},
    net::{SocketAddr, TcpStream},
    path::Path,
    time::Duration,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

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
                let plot_bars = PlotBars::new(symbol, input_file, data_type, output_file)?;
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
            let client_listen_addr = node_cfg.parsed_client_addr()?;
            let max_frame_bytes = cfg.max_frame_bytes;
            let limits = WireLimits {
                max_frame_bytes,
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
                let client_listener = TcpListener::bind(client_listen_addr).await?;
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
                        let client_task = spawn_client_listener(
                            client_listener,
                            runtime.client_handle(),
                            max_frame_bytes,
                        );
                        println!(
                            "Node {node_id} started (durability={}, peer_addr={listen_addr}, client_addr={client_listen_addr})",
                            cfg.durability_mode.durability_class()
                        );
                        tokio::signal::ctrl_c().await?;
                        client_task.abort();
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
                        let client_task = spawn_client_listener(
                            client_listener,
                            runtime.client_handle(),
                            max_frame_bytes,
                        );
                        println!(
                            "Node {node_id} started (durability={}, peer_addr={listen_addr}, client_addr={client_listen_addr})",
                            cfg.durability_mode.durability_class()
                        );
                        tokio::signal::ctrl_c().await?;
                        client_task.abort();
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
            max_bars,
            rng_seed,
        } => {
            let cluster_cfg = ClusterConfig::from_toml_file(&cluster_config)?;
            let market_cfg = MarketConfig::from_toml_file(&market_config)?;
            let strategy_cfg = StrategyConfig::from_toml_file(&strategy_config)?;
            let strategy = SmaCrossover::from_config(&strategy_cfg)?;

            let mut client_addrs = BTreeMap::new();
            for n in &cluster_cfg.nodes {
                client_addrs.insert(n.id, n.parsed_client_addr()?);
            }
            let mut submitter = TcpClusterSubmitter::new(client_addrs, cluster_cfg.max_frame_bytes);
            let member_ids: Vec<u64> = cluster_cfg.nodes.iter().map(|n| n.id).collect();
            let leader_hint = member_ids.first().copied();
            let mut driver = LockstepReplayDriver::new(
                market_cfg.market_publisher_id,
                strategy_cfg.strategy_client_id,
                member_ids,
                leader_hint,
                rng_seed,
                64,
            )?;

            if let (Some(manifest_path), Some(trace_path)) = (manifest, trace) {
                let manifest_bytes = std::fs::read(&manifest_path)?;
                let trace_bytes = std::fs::read(&trace_path)?;
                let parsed: TraceManifest = serde_json::from_slice(&manifest_bytes)?;
                let verified = parsed.verify(&trace_bytes)?;
                let report = driver.run_verified_trace(
                    &mut submitter,
                    market_cfg.to_genesis(),
                    &verified,
                )?;
                println!(
                    "Verified trace {} replayed: payloads_applied={}, genesis={:?}, durability={}",
                    parsed.trace_id,
                    report.payloads_applied,
                    report.genesis_outcome,
                    cluster_cfg.durability_mode.durability_class()
                );
            } else {
                let bars_path = format!("data/raw/bars/{}_bars.parquet", market_cfg.symbol);
                let mut bars = load_closed_bars_from_parquet(Path::new(&bars_path))?;
                if let Some(limit) = max_bars {
                    bars.truncate(limit);
                }
                println!(
                    "Running lockstep replay: symbol={}, bars={}, sma={}/{}, qty={}, durability={}",
                    market_cfg.symbol,
                    bars.len(),
                    strategy_cfg.short_window,
                    strategy_cfg.long_window,
                    strategy_cfg.order_qty_lots,
                    cluster_cfg.durability_mode.durability_class()
                );
                let (report, _) =
                    driver.run_bar_lockstep(&mut submitter, &market_cfg, &bars, strategy)?;
                println!(
                    "Replay complete: market_events_applied={}, orders_applied={}, not_submitted={}",
                    report.market_events_applied,
                    report.orders_applied,
                    report.not_submitted.len()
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

fn spawn_client_listener(
    listener: TcpListener,
    client_handle: NodeClientHandle,
    max_frame_bytes: usize,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let handle = client_handle.clone();
            tokio::spawn(async move {
                let mut len_buf = [0u8; 4];
                while stream.read_exact(&mut len_buf).await.is_ok() {
                    let len = u32::from_be_bytes(len_buf) as usize;
                    if len == 0 || len > max_frame_bytes {
                        break;
                    }
                    let mut payload = vec![0u8; len];
                    if stream.read_exact(&mut payload).await.is_err() {
                        break;
                    }
                    let resp_bytes = match handle.propose(payload).await {
                        Ok(Reply::NotLeader) => vec![0x01],
                        Ok(Reply::Retryable) => vec![0x02],
                        Ok(Reply::Applied {
                            outcome: Outcome::Success,
                            ..
                        }) => vec![0x03],
                        Ok(Reply::Applied {
                            outcome: Outcome::Rejected(err),
                            ..
                        }) => {
                            let mut out = vec![0x04];
                            out.extend_from_slice(err.to_string().as_bytes());
                            out
                        }
                        Err(_) => vec![0x02],
                    };
                    let resp_len = (resp_bytes.len() as u32).to_be_bytes();
                    if stream.write_all(&resp_len).await.is_err()
                        || stream.write_all(&resp_bytes).await.is_err()
                    {
                        break;
                    }
                }
            });
        }
    })
}

struct TcpClusterSubmitter {
    addrs: BTreeMap<u64, SocketAddr>,
    max_frame_bytes: usize,
}

impl TcpClusterSubmitter {
    fn new(addrs: BTreeMap<u64, SocketAddr>, max_frame_bytes: usize) -> Self {
        Self {
            addrs,
            max_frame_bytes,
        }
    }
}

impl ClusterSubmitter for TcpClusterSubmitter {
    fn submit_bytes(&mut self, target_node: u64, request_bytes: Vec<u8>) -> ClientReply {
        let Some(&addr) = self.addrs.get(&target_node) else {
            return ClientReply::Timeout;
        };
        let timeout = Duration::from_secs(5);
        let Ok(mut stream) = TcpStream::connect_timeout(&addr, timeout) else {
            return ClientReply::Timeout;
        };
        let _ = stream.set_read_timeout(Some(timeout));
        let _ = stream.set_write_timeout(Some(timeout));
        let len_bytes = (request_bytes.len() as u32).to_be_bytes();
        if stream.write_all(&len_bytes).is_err() || stream.write_all(&request_bytes).is_err() {
            return ClientReply::Timeout;
        }
        let mut resp_len_buf = [0u8; 4];
        if stream.read_exact(&mut resp_len_buf).is_err() {
            return ClientReply::Timeout;
        }
        let resp_len = u32::from_be_bytes(resp_len_buf) as usize;
        if resp_len == 0 || resp_len > self.max_frame_bytes {
            return ClientReply::Timeout;
        }
        let mut resp = vec![0u8; resp_len];
        if stream.read_exact(&mut resp).is_err() {
            return ClientReply::Timeout;
        }
        match resp[0] {
            0x01 => ClientReply::NotLeader { leader_hint: None },
            0x02 => ClientReply::Retryable,
            0x03 => ClientReply::Outcome(ApplyResponse {
                duplicate: false,
                outcome: Ok(BookResult { fills: Vec::new() }),
            }),
            0x04 => ClientReply::Outcome(ApplyResponse {
                duplicate: false,
                outcome: Err(ApplyError::Invalid(CommandError::InvalidOutcomeRecord)),
            }),
            _ => ClientReply::Timeout,
        }
    }
}

fn load_closed_bars_from_parquet(path: &Path) -> Result<Vec<ClosedBar>, Box<dyn Error>> {
    let file = File::open(path)?;
    let reader = ParquetRecordBatchReaderBuilder::try_new(file)?.build()?;
    let mut bars = Vec::new();
    for batch_res in reader {
        let batch = batch_res?;
        let schema = batch.schema();
        let ts_arr = batch
            .column(schema.index_of("timestamp")?)
            .as_any()
            .downcast_ref::<TimestampNanosecondArray>()
            .ok_or("invalid timestamp column")?;
        let open_arr = batch
            .column(schema.index_of("open")?)
            .as_any()
            .downcast_ref::<Float64Array>()
            .ok_or("invalid open column")?;
        let high_arr = batch
            .column(schema.index_of("high")?)
            .as_any()
            .downcast_ref::<Float64Array>()
            .ok_or("invalid high column")?;
        let low_arr = batch
            .column(schema.index_of("low")?)
            .as_any()
            .downcast_ref::<Float64Array>()
            .ok_or("invalid low column")?;
        let close_arr = batch
            .column(schema.index_of("close")?)
            .as_any()
            .downcast_ref::<Float64Array>()
            .ok_or("invalid close column")?;
        let volume_arr = batch
            .column(schema.index_of("volume")?)
            .as_any()
            .downcast_ref::<UInt64Array>()
            .ok_or("invalid volume column")?;

        for i in 0..batch.num_rows() {
            let ts = ts_arr.value(i);
            let to_ticks = |v: f64| -> i64 { (v * 10_000.0).round() as i64 };
            bars.push(ClosedBar {
                open_ts_ns: ts,
                close_ts_ns: ts.saturating_add(60_000_000_000),
                open: to_ticks(open_arr.value(i)),
                high: to_ticks(high_arr.value(i)),
                low: to_ticks(low_arr.value(i)),
                close: to_ticks(close_arr.value(i)),
                volume: volume_arr.value(i).min(i64::MAX as u64) as i64,
            });
        }
    }
    Ok(bars)
}
