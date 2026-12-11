//! Shared workload, open-loop timing, histogram/CI, and platform provenance helpers
//! for `benchmark` baselines `B1`–`B4` (`experiments.md` §3–4, §7; `limitations.md` §4.4).

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use rromes::common::DeterministicRng;
use rromes::common::types::sha256;
use rromes::execution::command::{
    Command as ExecCommand, Genesis, GenesisAccount, MarketEvent, MarketEventBody, Quote, Request,
    SCHEMA_VERSION, Side, SubmitOrder,
};
use serde::Serialize;

/// Benchmark baseline identifier (`B1`–`B4`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "UPPERCASE")]
#[allow(dead_code)]
pub enum BaselineId {
    B1,
    B2,
    B3,
    B4,
}

/// Generated deterministic workload shared identically across B1–B4.
#[allow(dead_code)]
pub struct BenchmarkWorkload {
    pub seed: u64,
    pub warmup_ops: usize,
    pub measured_ops: usize,
    pub genesis_request: Request,
    pub setup_requests: Vec<Request>,
    pub warmup_requests: Vec<Request>,
    pub measured_requests: Vec<Request>,
    pub genesis_sha256: String,
    pub workload_sha256: String,
    pub account_count: usize,
    pub initial_cash_per_account: i64,
    pub initial_position_per_account: i64,
}

/// Builds the deterministic `W4`-style workload with identical accounts and commands for B1–B4.
pub fn build_benchmark_workload(
    seed: u64,
    warmup_ops: usize,
    measured_ops: usize,
) -> BenchmarkWorkload {
    let market_publisher = 1u64;
    let external_account = 99u64;
    let initial_cash = 1_000_000_000i64;
    let initial_position = 10_000i64;

    let mut accounts = Vec::with_capacity(12);
    accounts.push(GenesisAccount {
        client_id: market_publisher,
        cash: initial_cash,
        position: initial_position,
    });
    for cid in 2..=11u64 {
        accounts.push(GenesisAccount {
            client_id: cid,
            cash: initial_cash,
            position: initial_position,
        });
    }
    accounts.push(GenesisAccount {
        client_id: external_account,
        cash: initial_cash,
        position: initial_position,
    });

    let account_count = accounts.len();
    let genesis_request = Request {
        schema_version: SCHEMA_VERSION,
        client_id: market_publisher,
        request_sequence: 1,
        command: ExecCommand::Genesis(Genesis {
            instrument: b"SPY".to_vec(),
            price_scale_exp: -4,
            accounts,
            market_publisher,
            external_account,
            max_price: 10_000_000,
            max_quantity: 100_000,
        }),
    };

    let setup_quote = Request {
        schema_version: SCHEMA_VERSION,
        client_id: market_publisher,
        request_sequence: 2,
        command: ExecCommand::MarketEvent(MarketEvent {
            trace_seq: 1,
            event_ts_ns: 1_704_292_200_000_000_000,
            body: MarketEventBody::Quote(Quote {
                bid_px: 5_000_000,
                bid_qty: 10_000,
                ask_px: 5_001_000,
                ask_qty: 10_000,
            }),
        }),
    };

    let mut rng = DeterministicRng::new(seed);
    let mut seq_by_client: BTreeMap<u64, u64> = BTreeMap::new();
    for cid in 2..=11u64 {
        seq_by_client.insert(cid, 0);
    }

    let mut next_order = |idx: usize| -> Request {
        let client_id = 2 + (idx as u64 % 10);
        let seq = seq_by_client.get_mut(&client_id).expect("client exists");
        *seq += 1;
        let side = if rng.next_u64().is_multiple_of(2) {
            Side::Buy
        } else {
            Side::Sell
        };
        let offset = (rng.next_u64() % 5) as i64 * 100;
        let limit_px = match side {
            Side::Buy => 5_000_000 + offset,
            Side::Sell => 5_001_000 - offset,
        };
        let qty = 1 + (rng.next_u64() % 5) as i64;
        Request {
            schema_version: SCHEMA_VERSION,
            client_id,
            request_sequence: *seq,
            command: ExecCommand::SubmitOrder(SubmitOrder {
                side,
                limit_px,
                qty,
            }),
        }
    };

    let mut warmup_requests = Vec::with_capacity(warmup_ops);
    for i in 0..warmup_ops {
        warmup_requests.push(next_order(i));
    }

    let mut measured_requests = Vec::with_capacity(measured_ops);
    for i in 0..measured_ops {
        measured_requests.push(next_order(warmup_ops + i));
    }

    let genesis_bytes = genesis_request.encode();
    let genesis_sha256 = hex_encode(&sha256(&genesis_bytes));

    let mut workload_bytes = Vec::new();
    workload_bytes.extend_from_slice(&genesis_bytes);
    workload_bytes.extend_from_slice(&setup_quote.encode());
    for req in &warmup_requests {
        workload_bytes.extend_from_slice(&req.encode());
    }
    for req in &measured_requests {
        workload_bytes.extend_from_slice(&req.encode());
    }
    let workload_sha256 = hex_encode(&sha256(&workload_bytes));

    BenchmarkWorkload {
        seed,
        warmup_ops,
        measured_ops,
        genesis_request,
        setup_requests: vec![setup_quote],
        warmup_requests,
        measured_requests,
        genesis_sha256,
        workload_sha256,
        account_count,
        initial_cash_per_account: initial_cash,
        initial_position_per_account: initial_position,
    }
}

pub fn hex_encode(bytes: &[u8; 32]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(64);
    for &b in bytes {
        s.push(HEX[(b >> 4) as usize] as char);
        s.push(HEX[(b & 0x0f) as usize] as char);
    }
    s
}

/// Sample collected for one open-loop operation.
#[derive(Debug, Clone, Copy)]
pub struct OpenLoopSample {
    pub intended_latency_ns: u64,
    pub service_latency_ns: u64,
    pub queue_delay_ns: u64,
    pub sync_latency_ns: u64,
}

/// Summary metrics for one repeat trial.
#[derive(Debug, Clone, Serialize)]
pub struct RepeatResult {
    pub repeat_index: usize,
    pub ops: usize,
    pub elapsed_ns: u64,
    pub throughput_ops_per_sec: f64,
    pub target_rate_ops_per_sec: u64,
    pub saturated_ops: usize,
    pub is_saturated: bool,
    pub intended_p50_ns: u64,
    pub intended_p90_ns: u64,
    pub intended_p99_ns: u64,
    pub intended_p999_ns: u64,
    pub intended_max_ns: u64,
    pub intended_mean_ns: f64,
    pub service_p99_ns: u64,
    pub sync_calls: u64,
    pub sync_p99_ns: u64,
    pub final_state_digest: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct HistogramBucket {
    pub le_ns: u64,
    pub count: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct BootstrapCi95 {
    pub median: f64,
    pub ci95_low: f64,
    pub ci95_high: f64,
    pub min: f64,
    pub max: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct PerfCounters {
    pub available: bool,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct PlatformProvenance {
    pub os: String,
    pub kernel: String,
    pub arch: String,
    pub cpu_model: String,
    pub rustc_version: String,
    pub git_commit: String,
    pub git_dirty: bool,
    pub cpu_pinning: String,
    pub frequency_governor: String,
    pub flush_policy: String,
    pub durability_class: String,
    pub g3_eligible: bool,
    pub perf_counters: PerfCounters,
}

#[derive(Debug, Clone, Serialize)]
pub struct WorkloadMetadata {
    pub seed: u64,
    pub warmup_ops: usize,
    pub measured_ops: usize,
    pub target_rate_ops_per_sec: u64,
    pub account_count: usize,
    pub initial_cash_per_account: i64,
    pub initial_position_per_account: i64,
    pub genesis_sha256: String,
    pub workload_sha256: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct BenchmarkReport {
    pub schema_version: String,
    pub baseline: BaselineId,
    pub mode_verified: String,
    pub sync_enabled: bool,
    pub consensus_enabled: bool,
    pub transport_enabled: bool,
    pub repeat_count: usize,
    pub workload: WorkloadMetadata,
    pub provenance: PlatformProvenance,
    pub throughput_ci95: BootstrapCi95,
    pub intended_p99_ns_ci95: BootstrapCi95,
    pub raw_histogram_ns: Vec<HistogramBucket>,
    pub repeats: Vec<RepeatResult>,
}

pub fn summarize_repeat(
    repeat_index: usize,
    samples: &[OpenLoopSample],
    elapsed: Duration,
    target_rate_ops_per_sec: u64,
    sync_calls: u64,
    final_state_digest: String,
) -> RepeatResult {
    let mut intended: Vec<u64> = samples.iter().map(|s| s.intended_latency_ns).collect();
    let mut service: Vec<u64> = samples.iter().map(|s| s.service_latency_ns).collect();
    let mut syncs: Vec<u64> = samples
        .iter()
        .filter(|s| s.sync_latency_ns > 0)
        .map(|s| s.sync_latency_ns)
        .collect();
    intended.sort_unstable();
    service.sort_unstable();
    syncs.sort_unstable();

    let ops = samples.len();
    let elapsed_ns = elapsed.as_nanos().max(1) as u64;
    let throughput_ops_per_sec = (ops as f64) / (elapsed_ns as f64 / 1_000_000_000.0);
    let saturated_ops = samples.iter().filter(|s| s.queue_delay_ns > 0).count();
    let is_saturated =
        saturated_ops > 0 || throughput_ops_per_sec < (target_rate_ops_per_sec as f64) * 0.95;

    let sum_intended: u128 = intended.iter().map(|&v| u128::from(v)).sum();
    let intended_mean_ns = if ops == 0 {
        0.0
    } else {
        sum_intended as f64 / ops as f64
    };

    RepeatResult {
        repeat_index,
        ops,
        elapsed_ns,
        throughput_ops_per_sec,
        target_rate_ops_per_sec,
        saturated_ops,
        is_saturated,
        intended_p50_ns: percentile(&intended, 0.50),
        intended_p90_ns: percentile(&intended, 0.90),
        intended_p99_ns: percentile(&intended, 0.99),
        intended_p999_ns: percentile(&intended, 0.999),
        intended_max_ns: intended.last().copied().unwrap_or(0),
        intended_mean_ns,
        service_p99_ns: percentile(&service, 0.99),
        sync_calls,
        sync_p99_ns: percentile(&syncs, 0.99),
        final_state_digest,
    }
}

fn percentile(sorted: &[u64], p: f64) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    let idx = ((sorted.len() as f64 - 1.0) * p).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

pub fn build_histogram(samples: &[u64]) -> Vec<HistogramBucket> {
    let edges: [u64; 22] = [
        100,
        250,
        500,
        1_000,
        2_500,
        5_000,
        10_000,
        25_000,
        50_000,
        100_000,
        250_000,
        500_000,
        1_000_000,
        2_500_000,
        5_000_000,
        10_000_000,
        25_000_000,
        50_000_000,
        100_000_000,
        250_000_000,
        1_000_000_000,
        u64::MAX,
    ];
    let mut counts = vec![0u64; edges.len()];
    for &v in samples {
        for (i, &edge) in edges.iter().enumerate() {
            if v <= edge {
                counts[i] += 1;
                break;
            }
        }
    }
    edges
        .into_iter()
        .zip(counts)
        .filter(|&(_, c)| c > 0)
        .map(|(le_ns, count)| HistogramBucket { le_ns, count })
        .collect()
}

pub fn bootstrap_ci95(values: &[f64], seed: u64) -> BootstrapCi95 {
    if values.is_empty() {
        return BootstrapCi95 {
            median: 0.0,
            ci95_low: 0.0,
            ci95_high: 0.0,
            min: 0.0,
            max: 0.0,
        };
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let median = sorted[sorted.len() / 2];
    let min = sorted[0];
    let max = *sorted.last().unwrap_or(&0.0);

    let mut rng = DeterministicRng::new(seed ^ 0xB007_574A);
    let n = values.len();
    let resamples = 1000usize;
    let mut medians = Vec::with_capacity(resamples);
    let mut buf = Vec::with_capacity(n);
    for _ in 0..resamples {
        buf.clear();
        for _ in 0..n {
            let idx = (rng.next_u64() as usize) % n;
            buf.push(values[idx]);
        }
        buf.sort_by(|a, b| a.total_cmp(b));
        medians.push(buf[n / 2]);
    }
    medians.sort_by(|a, b| a.total_cmp(b));
    let low_idx = ((resamples as f64) * 0.025).floor() as usize;
    let high_idx = ((resamples as f64) * 0.975).ceil() as usize;
    BootstrapCi95 {
        median,
        ci95_low: medians[low_idx.min(resamples - 1)],
        ci95_high: medians[high_idx.min(resamples - 1)],
        min,
        max,
    }
}

pub fn collect_provenance(sync_enabled: bool) -> PlatformProvenance {
    let os = cmd_output("uname", &["-s"]).unwrap_or_else(|| std::env::consts::OS.to_owned());
    let kernel = cmd_output("uname", &["-r"]).unwrap_or_else(|| "unknown".to_owned());
    let arch = std::env::consts::ARCH.to_owned();
    let cpu_model = if os == "Darwin" {
        cmd_output("sysctl", &["-n", "machdep.cpu.brand_string"]).unwrap_or_else(|| arch.clone())
    } else {
        fs::read_to_string("/proc/cpuinfo")
            .ok()
            .and_then(|s| {
                s.lines()
                    .find(|l| l.starts_with("model name"))
                    .and_then(|l| l.split(':').nth(1))
                    .map(|v| v.trim().to_owned())
            })
            .unwrap_or_else(|| arch.clone())
    };
    let rustc_version = cmd_output("rustc", &["--version"]).unwrap_or_else(|| "unknown".to_owned());
    let git_commit = cmd_output("git", &["rev-parse", "--short", "HEAD"])
        .unwrap_or_else(|| "unknown".to_owned());
    let git_dirty = cmd_output("git", &["status", "--porcelain"]).is_some_and(|s| !s.is_empty());

    let (flush_policy, durability_class, g3_eligible) = if !sync_enabled {
        ("none".to_owned(), "non-durable".to_owned(), false)
    } else if os == "Linux" {
        ("fdatasync".to_owned(), "durable".to_owned(), true)
    } else if os == "Darwin" {
        ("F_FULLFSYNC".to_owned(), "non-durable".to_owned(), false)
    } else {
        ("unknown".to_owned(), "non-durable".to_owned(), false)
    };

    let perf_counters = if os == "Linux" {
        PerfCounters {
            available: false,
            reason: "perf_not_invoked_in_harness".to_owned(),
        }
    } else {
        PerfCounters {
            available: false,
            reason: "unsupported_host_not_linux".to_owned(),
        }
    };

    PlatformProvenance {
        os,
        kernel,
        arch,
        cpu_model,
        rustc_version,
        git_commit,
        git_dirty,
        cpu_pinning: "unpinned".to_owned(),
        frequency_governor: "uncontrolled".to_owned(),
        flush_policy,
        durability_class,
        g3_eligible,
        perf_counters,
    }
}

fn cmd_output(bin: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(bin).args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    if s.is_empty() { None } else { Some(s) }
}

pub fn write_report_json(path: &Path, report: &BenchmarkReport) -> Result<(), String> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .map_err(|e| format!("create_dir_all {}: {e}", parent.display()))?;
    }
    let json =
        serde_json::to_string_pretty(report).map_err(|e| format!("serialize report: {e}"))?;
    fs::write(path, format!("{json}\n")).map_err(|e| format!("write {}: {e}", path.display()))
}

pub fn spin_wait_until(target: Instant) {
    while Instant::now() < target {
        std::hint::spin_loop();
    }
}
