//! Benchmark harness for `B1` (pure in-memory `AppState::apply`) and
//! `B2` (single-node `AppState::apply` + `storage` durable WAL adapter, no consensus).

#[path = "common.rs"]
mod common;

use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use clap::{Parser, ValueEnum};
use rromes::execution::digest::state_digests;
use rromes::execution::state::AppState;
use rromes::raft::{EntryKind, LogEntry, PersistBatch, PersistToken};
use rromes::storage::wal::WalConfig;
use rromes::storage::{NodeStorage, PersistencePort};

use common::{
    BaselineId, BenchmarkReport, OpenLoopSample, WorkloadMetadata, bootstrap_ci95,
    build_benchmark_workload, build_histogram, collect_provenance, hex_encode, spin_wait_until,
    summarize_repeat, write_report_json,
};

#[derive(Debug, Clone, Copy, ValueEnum)]
enum MatcherBaseline {
    B1,
    B2,
}

#[derive(Debug, Parser)]
#[command(
    name = "matcher",
    about = "B1/B2 single-node matcher benchmark harness"
)]
struct Cli {
    #[arg(long, value_enum)]
    baseline: MatcherBaseline,

    #[arg(long)]
    output: PathBuf,

    #[arg(long, default_value_t = 500)]
    ops: usize,

    #[arg(long, default_value_t = 100)]
    warmup: usize,

    #[arg(long, default_value_t = 5)]
    repeats: usize,

    #[arg(long, default_value_t = 2_000)]
    rate: u64,

    #[arg(long, default_value_t = 42)]
    seed: u64,

    #[arg(long, hide = true)]
    bench: bool,
}

fn run_trial_b1(
    workload: &common::BenchmarkWorkload,
    target_rate: u64,
    repeat_index: usize,
) -> Result<(common::RepeatResult, Vec<u64>), String> {
    let mut app = AppState::new();
    let mut index = 1u64;

    app.apply(index, &workload.genesis_request)
        .map_err(|e| format!("genesis apply failed: {e}"))?;
    index += 1;

    for req in &workload.setup_requests {
        app.apply(index, req)
            .map_err(|e| format!("setup apply failed: {e}"))?;
        index += 1;
    }

    for req in &workload.warmup_requests {
        app.apply(index, req)
            .map_err(|e| format!("warmup apply failed: {e}"))?;
        index += 1;
    }

    let interval_ns = 1_000_000_000u64 / target_rate.max(1);
    let mut samples = Vec::with_capacity(workload.measured_requests.len());
    let t0 = Instant::now();

    for (k, req) in workload.measured_requests.iter().enumerate() {
        let t_sched = t0 + Duration::from_nanos(k as u64 * interval_ns);
        spin_wait_until(t_sched);
        let t_submit = Instant::now();
        let queue_delay_ns = t_submit.saturating_duration_since(t_sched).as_nanos() as u64;

        app.apply(index, req)
            .map_err(|e| format!("measured apply failed at {index}: {e}"))?;
        index += 1;

        let t_ack = Instant::now();
        samples.push(OpenLoopSample {
            intended_latency_ns: t_ack.saturating_duration_since(t_sched).as_nanos() as u64,
            service_latency_ns: t_ack.saturating_duration_since(t_submit).as_nanos() as u64,
            queue_delay_ns,
            sync_latency_ns: 0,
        });
    }

    let elapsed = t0.elapsed();
    let digests = state_digests(&app).map_err(|e| format!("state_digests failed: {e}"))?;
    let final_digest = hex_encode(&digests.state);
    let intended_ns: Vec<u64> = samples.iter().map(|s| s.intended_latency_ns).collect();
    let summary = summarize_repeat(
        repeat_index,
        &samples,
        elapsed,
        target_rate,
        0,
        final_digest,
    );
    Ok((summary, intended_ns))
}

fn run_trial_b2(
    workload: &common::BenchmarkWorkload,
    target_rate: u64,
    repeat_index: usize,
) -> Result<(common::RepeatResult, Vec<u64>), String> {
    let tmp_dir = std::env::temp_dir().join(format!(
        "rromes_bench_b2_{}_{}",
        std::process::id(),
        repeat_index
    ));
    let _ = fs::remove_dir_all(&tmp_dir);
    fs::create_dir_all(&tmp_dir).map_err(|e| format!("create tmp dir: {e}"))?;

    let mut storage = NodeStorage::init_fresh_os(&tmp_dir, "node-b2", WalConfig::default())
        .map_err(|e| format!("init NodeStorage: {e}"))?;
    let mut app = AppState::new();
    let mut index = 1u64;
    let mut token = 1u64;

    let mut persist_and_apply = |req: &rromes::execution::command::Request| -> Result<u64, String> {
        let bytes = req.encode();
        let batch = PersistBatch {
            token: PersistToken(token),
            hard_state: None,
            truncate_from: None,
            append: vec![LogEntry {
                index,
                term: 1,
                kind: EntryKind::Command(bytes),
            }],
        };
        token += 1;
        let t_sync_start = Instant::now();
        storage
            .persist(&batch)
            .map_err(|e| format!("WAL persist failed at {index}: {e}"))?;
        let sync_ns = t_sync_start.elapsed().as_nanos() as u64;
        app.apply(index, req)
            .map_err(|e| format!("apply failed at {index}: {e}"))?;
        index += 1;
        Ok(sync_ns)
    };

    persist_and_apply(&workload.genesis_request)?;
    for req in &workload.setup_requests {
        persist_and_apply(req)?;
    }
    for req in &workload.warmup_requests {
        persist_and_apply(req)?;
    }

    let interval_ns = 1_000_000_000u64 / target_rate.max(1);
    let mut samples = Vec::with_capacity(workload.measured_requests.len());
    let mut sync_calls = 0u64;
    let t0 = Instant::now();

    for (k, req) in workload.measured_requests.iter().enumerate() {
        let t_sched = t0 + Duration::from_nanos(k as u64 * interval_ns);
        spin_wait_until(t_sched);
        let t_submit = Instant::now();
        let queue_delay_ns = t_submit.saturating_duration_since(t_sched).as_nanos() as u64;

        let sync_ns = persist_and_apply(req)?;
        sync_calls += 1;

        let t_ack = Instant::now();
        samples.push(OpenLoopSample {
            intended_latency_ns: t_ack.saturating_duration_since(t_sched).as_nanos() as u64,
            service_latency_ns: t_ack.saturating_duration_since(t_submit).as_nanos() as u64,
            queue_delay_ns,
            sync_latency_ns: sync_ns,
        });
    }

    let elapsed = t0.elapsed();
    let digests = state_digests(&app).map_err(|e| format!("state_digests failed: {e}"))?;
    let final_digest = hex_encode(&digests.state);
    let intended_ns: Vec<u64> = samples.iter().map(|s| s.intended_latency_ns).collect();
    let summary = summarize_repeat(
        repeat_index,
        &samples,
        elapsed,
        target_rate,
        sync_calls,
        final_digest,
    );
    drop(storage);
    let _ = fs::remove_dir_all(&tmp_dir);
    Ok((summary, intended_ns))
}

fn run(cli: Cli) -> Result<(), String> {
    if cli.ops == 0 || cli.repeats == 0 {
        return Err("--ops and --repeats must be >= 1".to_owned());
    }
    let workload = build_benchmark_workload(cli.seed, cli.warmup, cli.ops);
    let (baseline_id, mode_verified, sync_enabled) = match cli.baseline {
        MatcherBaseline::B1 => (BaselineId::B1, "b1_apply_only", false),
        MatcherBaseline::B2 => (BaselineId::B2, "b2_apply_plus_wal", true),
    };

    let mut repeats = Vec::with_capacity(cli.repeats);
    let mut all_intended = Vec::with_capacity(cli.repeats * cli.ops);

    for r in 0..cli.repeats {
        let (rep, intended_ns) = match cli.baseline {
            MatcherBaseline::B1 => run_trial_b1(&workload, cli.rate, r)?,
            MatcherBaseline::B2 => run_trial_b2(&workload, cli.rate, r)?,
        };
        all_intended.extend(intended_ns);
        repeats.push(rep);
    }

    let throughputs: Vec<f64> = repeats.iter().map(|r| r.throughput_ops_per_sec).collect();
    let p99s: Vec<f64> = repeats.iter().map(|r| r.intended_p99_ns as f64).collect();

    let report = BenchmarkReport {
        schema_version: "2.0.0".to_owned(),
        baseline: baseline_id,
        mode_verified: mode_verified.to_owned(),
        sync_enabled,
        consensus_enabled: false,
        transport_enabled: false,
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

    write_report_json(&cli.output, &report)?;
    Ok(())
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("matcher benchmark error: {e}");
            ExitCode::from(1)
        }
    }
}
