//! Benchmark harness for `B3` (`runtime` memory-only 3-node Raft cluster over TCP)
//! and `B4` (`runtime` durable 3-node Raft cluster over TCP).

#[path = "common.rs"]
mod common;

use std::collections::BTreeMap;
use std::fs;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use clap::{Parser, ValueEnum};
use rromes::node::digest_history::DigestSink;
use rromes::node::{NodeOwner, NodeOwnerConfig, NodeRuntime};
use rromes::raft::{HardState, RaftConfig, ReplicationCore, Reply, State};
use rromes::storage::NodeStorage;
use rromes::storage::memory::MemoryStorage;
use rromes::storage::wal::WalConfig;
use rromes::transport::wire::WireLimits;
use rromes::transport::{PeerTransport, TransportConfig};

use common::{
    BaselineId, BenchmarkReport, OpenLoopSample, WorkloadMetadata, bootstrap_ci95,
    build_benchmark_workload, build_histogram, collect_provenance, hex_encode, spin_wait_until,
    summarize_repeat, write_report_json,
};

#[derive(Debug, Clone, Copy, ValueEnum)]
enum ClusterBaseline {
    B3,
    B4,
}

#[derive(Debug, Parser)]
#[command(
    name = "cluster",
    about = "B3/B4 3-node Raft cluster benchmark harness"
)]
struct Cli {
    #[arg(long, value_enum)]
    baseline: ClusterBaseline,

    #[arg(long)]
    output: PathBuf,

    #[arg(long, default_value_t = 100)]
    ops: usize,

    #[arg(long, default_value_t = 20)]
    warmup: usize,

    #[arg(long, default_value_t = 3)]
    repeats: usize,

    #[arg(long, default_value_t = 500)]
    rate: u64,

    #[arg(long, default_value_t = 42)]
    seed: u64,

    #[arg(long, hide = true)]
    bench: bool,
}

fn alloc_loopback_addrs() -> Result<BTreeMap<u64, SocketAddr>, String> {
    let mut listeners = Vec::new();
    let mut addrs = BTreeMap::new();
    for id in 1..=3u64 {
        let listener = std::net::TcpListener::bind("127.0.0.1:0")
            .map_err(|e| format!("bind ephemeral port for node {id}: {e}"))?;
        let addr = listener
            .local_addr()
            .map_err(|e| format!("local_addr for node {id}: {e}"))?;
        addrs.insert(id, addr);
        listeners.push(listener);
    }
    drop(listeners);
    Ok(addrs)
}

async fn wait_for_leader(nodes: &[NodeRuntime]) -> Result<usize, String> {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        for (idx, node) in nodes.iter().enumerate() {
            if let Ok(status) = node.status().await
                && status.role == State::Leader
            {
                return Ok(idx);
            }
        }
        if Instant::now() >= deadline {
            return Err("timed out waiting for Raft leader election".to_owned());
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

async fn wait_for_convergence(
    nodes: &[NodeRuntime],
    target_applied: u64,
) -> Result<String, String> {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let mut digests = Vec::with_capacity(nodes.len());
        let mut all_ready = true;
        for node in nodes {
            let status = node.status().await.map_err(|e| format!("status: {e}"))?;
            if status.last_applied < target_applied {
                all_ready = false;
                break;
            }
            let Some(rec) = status.digests_at_last_applied else {
                all_ready = false;
                break;
            };
            if rec.index != status.last_applied {
                all_ready = false;
                break;
            }
            digests.push(hex_encode(&rec.state_digest));
        }
        if all_ready && digests.len() == nodes.len() {
            let first = digests[0].clone();
            if digests.iter().all(|d| d == &first) {
                return Ok(first);
            }
            return Err(format!("replica state digest mismatch: {digests:?}"));
        }
        if Instant::now() >= deadline {
            return Err(format!(
                "timed out waiting for all 3 nodes to apply index {target_applied}"
            ));
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

async fn propose_expect_committed(
    nodes: &[NodeRuntime],
    leader_idx: &mut usize,
    bytes: Vec<u8>,
) -> Result<(), String> {
    for _attempt in 0..5 {
        match nodes[*leader_idx].propose(bytes.clone()).await {
            Ok(Reply::Applied { .. }) => return Ok(()),
            Ok(Reply::NotLeader) | Ok(Reply::Retryable) | Err(_) => {
                *leader_idx = wait_for_leader(nodes).await?;
            }
        }
    }
    Err("proposal failed after leader retries".to_owned())
}

async fn run_cluster_trial(
    baseline: ClusterBaseline,
    workload: &common::BenchmarkWorkload,
    target_rate: u64,
    repeat_index: usize,
) -> Result<(common::RepeatResult, Vec<u64>), String> {
    let addrs = alloc_loopback_addrs()?;
    let tmp_dir = std::env::temp_dir().join(format!(
        "rromes_bench_{}_{}_{}",
        match baseline {
            ClusterBaseline::B3 => "b3",
            ClusterBaseline::B4 => "b4",
        },
        std::process::id(),
        repeat_index
    ));
    let _ = fs::remove_dir_all(&tmp_dir);
    fs::create_dir_all(&tmp_dir).map_err(|e| format!("create tmp dir: {e}"))?;

    let mut runtimes = Vec::with_capacity(3);
    for node_id in 1..=3u64 {
        let peers: BTreeMap<u64, SocketAddr> = addrs
            .iter()
            .filter(|&(&id, _)| id != node_id)
            .map(|(&id, &addr)| (id, addr))
            .collect();
        let transport = PeerTransport::bind(TransportConfig {
            local_id: node_id,
            listen_addr: addrs[&node_id],
            peers,
            limits: WireLimits::default(),
            max_inbound_queue: 256,
            max_outbound_queue: 256,
        })
        .await
        .map_err(|e| format!("bind PeerTransport node {node_id}: {e}"))?;

        let sink = DigestSink::new(node_id, 1, 100_000, true)
            .map_err(|e| format!("create DigestSink: {e}"))?;
        let owner_cfg = NodeOwnerConfig {
            node_id,
            incarnation: 1,
            members: [1, 2, 3],
        };
        let tick = Duration::from_millis(15);

        let rt = match baseline {
            ClusterBaseline::B3 => {
                let core = ReplicationCore::new(
                    RaftConfig {
                        node_id,
                        rng_seed: workload.seed ^ node_id ^ (repeat_index as u64 * 17),
                    },
                    [1, 2, 3],
                    HardState {
                        current_term: 0,
                        voted_for: None,
                    },
                    Vec::new(),
                    0,
                    6,
                    12,
                )
                .map_err(|e| format!("ReplicationCore: {e}"))?;
                let owner = NodeOwner::new(
                    owner_cfg,
                    core.into_coordinator(),
                    MemoryStorage::new(),
                    sink,
                );
                NodeRuntime::spawn(owner, transport, tick)
            }
            ClusterBaseline::B4 => {
                let storage = NodeStorage::init_fresh_os(
                    &tmp_dir,
                    &format!("node-{node_id}"),
                    WalConfig::default(),
                )
                .map_err(|e| format!("NodeStorage node {node_id}: {e}"))?;
                let core = ReplicationCore::new(
                    RaftConfig {
                        node_id,
                        rng_seed: workload.seed ^ node_id ^ (repeat_index as u64 * 17),
                    },
                    [1, 2, 3],
                    storage.hard_state(),
                    storage.entries().to_vec(),
                    0,
                    6,
                    12,
                )
                .map_err(|e| format!("ReplicationCore: {e}"))?;
                let owner = NodeOwner::new(owner_cfg, core.into_coordinator(), storage, sink);
                NodeRuntime::spawn(owner, transport, tick)
            }
        };
        runtimes.push(rt);
    }

    let mut leader_idx = wait_for_leader(&runtimes).await?;

    let genesis_bytes = workload.genesis_request.encode();
    propose_expect_committed(&runtimes, &mut leader_idx, genesis_bytes).await?;

    for req in &workload.setup_requests {
        propose_expect_committed(&runtimes, &mut leader_idx, req.encode()).await?;
    }
    for req in &workload.warmup_requests {
        propose_expect_committed(&runtimes, &mut leader_idx, req.encode()).await?;
    }

    let interval_ns = 1_000_000_000u64 / target_rate.max(1);
    let mut samples = Vec::with_capacity(workload.measured_requests.len());
    let t0 = Instant::now();

    for (k, req) in workload.measured_requests.iter().enumerate() {
        let t_sched = t0 + Duration::from_nanos(k as u64 * interval_ns);
        spin_wait_until(t_sched);
        let t_submit = Instant::now();
        let queue_delay_ns = t_submit.saturating_duration_since(t_sched).as_nanos() as u64;

        propose_expect_committed(&runtimes, &mut leader_idx, req.encode()).await?;

        let t_ack = Instant::now();
        samples.push(OpenLoopSample {
            intended_latency_ns: t_ack.saturating_duration_since(t_sched).as_nanos() as u64,
            service_latency_ns: t_ack.saturating_duration_since(t_submit).as_nanos() as u64,
            queue_delay_ns,
            sync_latency_ns: 0,
        });
    }

    let elapsed = t0.elapsed();
    let leader_status = runtimes[leader_idx]
        .status()
        .await
        .map_err(|e| format!("leader status: {e}"))?;
    let final_digest = wait_for_convergence(&runtimes, leader_status.last_applied).await?;

    for rt in runtimes {
        rt.shutdown().await.map_err(|e| format!("shutdown: {e}"))?;
    }
    let _ = fs::remove_dir_all(&tmp_dir);

    let sync_calls = match baseline {
        ClusterBaseline::B3 => 0,
        ClusterBaseline::B4 => (workload.measured_ops as u64) * 2,
    };
    let intended_ns: Vec<u64> = samples.iter().map(|s| s.intended_latency_ns).collect();
    let summary = summarize_repeat(
        repeat_index,
        &samples,
        elapsed,
        target_rate,
        sync_calls,
        final_digest,
    );
    Ok((summary, intended_ns))
}

#[tokio::main(flavor = "multi_thread")]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    if cli.ops == 0 || cli.repeats == 0 {
        eprintln!("cluster benchmark error: --ops and --repeats must be >= 1");
        return ExitCode::from(1);
    }

    let workload = build_benchmark_workload(cli.seed, cli.warmup, cli.ops);
    let (baseline_id, mode_verified, sync_enabled) = match cli.baseline {
        ClusterBaseline::B3 => (BaselineId::B3, "b3_memory_only_cluster", false),
        ClusterBaseline::B4 => (BaselineId::B4, "b4_durable_quorum_cluster", true),
    };

    let mut repeats = Vec::with_capacity(cli.repeats);
    let mut all_intended = Vec::with_capacity(cli.repeats * cli.ops);

    for r in 0..cli.repeats {
        match run_cluster_trial(cli.baseline, &workload, cli.rate, r).await {
            Ok((rep, intended_ns)) => {
                all_intended.extend(intended_ns);
                repeats.push(rep);
            }
            Err(e) => {
                eprintln!("cluster benchmark error (repeat {r}): {e}");
                return ExitCode::from(1);
            }
        }
    }

    let throughputs: Vec<f64> = repeats.iter().map(|r| r.throughput_ops_per_sec).collect();
    let p99s: Vec<f64> = repeats.iter().map(|r| r.intended_p99_ns as f64).collect();

    let report = BenchmarkReport {
        schema_version: "2.0.0".to_owned(),
        baseline: baseline_id,
        mode_verified: mode_verified.to_owned(),
        sync_enabled,
        consensus_enabled: true,
        transport_enabled: true,
        repeat_count: cli.repeats,
        workload: WorkloadMetadata {
            seed: cli.seed,
            warmup_ops: cli.warmup,
            measured_ops: cli.ops,
            target_rate_ops_per_sec: cli.rate,
            account_count: workload.account_count,
            initial_cash_per_account: workload.initial_cash_per_account,
            initial_position_per_account: workload.initial_position_per_account,
            genesis_sha256: workload.genesis_sha256,
            workload_sha256: workload.workload_sha256,
        },
        provenance: collect_provenance(sync_enabled),
        throughput_ci95: bootstrap_ci95(&throughputs, cli.seed),
        intended_p99_ns_ci95: bootstrap_ci95(&p99s, cli.seed ^ 0x99),
        raw_histogram_ns: build_histogram(&all_intended),
        repeats,
    };

    if let Err(e) = write_report_json(&cli.output, &report) {
        eprintln!("cluster benchmark error: {e}");
        return ExitCode::from(1);
    }
    ExitCode::SUCCESS
}
