//! Contract tests for `benchmark` benchmarks `B1`–`B4` (`experiments.md` §3–4, §7; `limitations.md` §4.4).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

fn temp_dir(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rromes_m07_t02_{}_{}", label, std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn run_bench_bin(bench_name: &str, args: &[&str], output_json: &Path) -> Value {
    let mut cmd = Command::new("cargo");
    cmd.arg("bench")
        .arg("--bench")
        .arg(bench_name)
        .arg("--")
        .args(args)
        .arg("--output")
        .arg(output_json);
    let out = cmd.output().expect("invoke cargo bench");
    assert!(
        out.status.success(),
        "cargo bench --bench {bench_name} failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let raw = fs::read_to_string(output_json).expect("read benchmark JSON output");
    serde_json::from_str(&raw).expect("parse benchmark JSON output")
}

fn validate_provenance(report: &Value) -> Result<(), String> {
    let prov = report
        .get("provenance")
        .ok_or_else(|| "missing provenance".to_owned())?;
    for key in [
        "os",
        "kernel",
        "arch",
        "cpu_model",
        "rustc_version",
        "cpu_pinning",
        "frequency_governor",
        "flush_policy",
        "durability_class",
    ] {
        let val = prov
            .get(key)
            .and_then(Value::as_str)
            .ok_or_else(|| format!("missing provenance.{key}"))?;
        if val.trim().is_empty() {
            return Err(format!("empty provenance.{key}"));
        }
    }
    let perf = prov
        .get("perf_counters")
        .ok_or_else(|| "missing provenance.perf_counters".to_owned())?;
    if !cfg!(target_os = "linux") && perf.get("available").and_then(Value::as_bool) != Some(false) {
        return Err("non-Linux host must report perf_counters.available=false".to_owned());
    }
    Ok(())
}

#[test]
fn b1_and_b2_share_workload_account_semantics_and_mode_selection() {
    let dir = temp_dir("b1_b2");
    let b1_path = dir.join("b1.json");
    let b2_path = dir.join("b2.json");

    let b1 = run_bench_bin(
        "matcher",
        &[
            "--baseline",
            "b1",
            "--ops",
            "25",
            "--warmup",
            "5",
            "--repeats",
            "2",
            "--rate",
            "5000",
            "--seed",
            "42",
        ],
        &b1_path,
    );
    let b2 = run_bench_bin(
        "matcher",
        &[
            "--baseline",
            "b2",
            "--ops",
            "25",
            "--warmup",
            "5",
            "--repeats",
            "2",
            "--rate",
            "200",
            "--seed",
            "42",
        ],
        &b2_path,
    );

    assert_eq!(b1["baseline"], "B1");
    assert_eq!(b1["mode_verified"], "b1_apply_only");
    assert_eq!(b1["sync_enabled"], false);
    assert_eq!(b1["consensus_enabled"], false);
    assert_eq!(b1["provenance"]["flush_policy"], "none");
    assert_eq!(b1["repeats"][0]["sync_calls"], 0);

    assert_eq!(b2["baseline"], "B2");
    assert_eq!(b2["mode_verified"], "b2_apply_plus_wal");
    assert_eq!(b2["sync_enabled"], true);
    assert_eq!(b2["consensus_enabled"], false);
    assert_ne!(b2["provenance"]["flush_policy"], "none");
    assert_eq!(b2["repeats"][0]["sync_calls"], 25);

    assert_eq!(
        b1["workload"]["workload_sha256"],
        b2["workload"]["workload_sha256"]
    );
    assert_eq!(
        b1["workload"]["genesis_sha256"],
        b2["workload"]["genesis_sha256"]
    );
    assert_eq!(
        b1["workload"]["account_count"],
        b2["workload"]["account_count"]
    );
    assert_eq!(
        b1["repeats"][0]["final_state_digest"],
        b2["repeats"][0]["final_state_digest"]
    );

    validate_provenance(&b1).expect("B1 provenance valid");
    validate_provenance(&b2).expect("B2 provenance valid");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn b3_and_b4_share_workload_and_enforce_sync_exclusion_vs_inclusion() {
    let dir = temp_dir("b3_b4");
    let b1_path = dir.join("b1.json");
    let b3_path = dir.join("b3.json");
    let b4_path = dir.join("b4.json");

    let b1 = run_bench_bin(
        "matcher",
        &[
            "--baseline",
            "b1",
            "--ops",
            "20",
            "--warmup",
            "5",
            "--repeats",
            "2",
            "--rate",
            "5000",
            "--seed",
            "42",
        ],
        &b1_path,
    );
    let b3 = run_bench_bin(
        "cluster",
        &[
            "--baseline",
            "b3",
            "--ops",
            "20",
            "--warmup",
            "5",
            "--repeats",
            "2",
            "--rate",
            "500",
            "--seed",
            "42",
        ],
        &b3_path,
    );
    let b4 = run_bench_bin(
        "cluster",
        &[
            "--baseline",
            "b4",
            "--ops",
            "20",
            "--warmup",
            "5",
            "--repeats",
            "2",
            "--rate",
            "100",
            "--seed",
            "42",
        ],
        &b4_path,
    );

    assert_eq!(b3["baseline"], "B3");
    assert_eq!(b3["mode_verified"], "b3_memory_only_cluster");
    assert_eq!(b3["sync_enabled"], false);
    assert_eq!(b3["consensus_enabled"], true);
    assert_eq!(b3["transport_enabled"], true);
    assert_eq!(b3["provenance"]["flush_policy"], "none");
    assert_eq!(b3["provenance"]["durability_class"], "non-durable");
    assert_eq!(b3["provenance"]["g3_eligible"], false);
    assert_eq!(b3["repeats"][0]["sync_calls"], 0);

    assert_eq!(b4["baseline"], "B4");
    assert_eq!(b4["mode_verified"], "b4_durable_quorum_cluster");
    assert_eq!(b4["sync_enabled"], true);
    assert_eq!(b4["consensus_enabled"], true);
    assert_eq!(b4["transport_enabled"], true);
    assert_ne!(b4["provenance"]["flush_policy"], "none");
    assert!(b4["repeats"][0]["sync_calls"].as_u64().unwrap_or(0) > 0);

    for rep in [&b3, &b4] {
        assert_eq!(
            rep["workload"]["workload_sha256"],
            b1["workload"]["workload_sha256"]
        );
        assert_eq!(
            rep["workload"]["genesis_sha256"],
            b1["workload"]["genesis_sha256"]
        );
        assert_eq!(
            rep["repeats"][0]["final_state_digest"],
            b1["repeats"][0]["final_state_digest"]
        );
        validate_provenance(rep).expect("cluster provenance valid");
    }

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn open_loop_intended_arrival_records_queueing_and_saturation() {
    let dir = temp_dir("saturation");
    let out_path = dir.join("b2_saturated.json");

    // 50,000 ops/sec (20 us interval) against synchronous WAL persist intentionally saturates.
    let rep = run_bench_bin(
        "matcher",
        &[
            "--baseline",
            "b2",
            "--ops",
            "25",
            "--warmup",
            "5",
            "--repeats",
            "2",
            "--rate",
            "50000",
            "--seed",
            "42",
        ],
        &out_path,
    );

    let r0 = &rep["repeats"][0];
    assert_eq!(
        r0["is_saturated"], true,
        "expected saturation at 50k ops/s: {r0}"
    );
    assert!(
        r0["saturated_ops"].as_u64().unwrap_or(0) > 0,
        "expected saturated_ops > 0: {r0}"
    );
    let intended_p99 = r0["intended_p99_ns"].as_u64().unwrap_or(0);
    let service_p99 = r0["service_p99_ns"].as_u64().unwrap_or(0);
    assert!(
        intended_p99 >= service_p99,
        "intended_p99_ns ({intended_p99}) must be >= service_p99_ns ({service_p99})"
    );
    assert!(
        !rep["raw_histogram_ns"]
            .as_array()
            .expect("raw_histogram_ns")
            .is_empty(),
        "raw histogram must be retained"
    );
    assert!(rep["throughput_ci95"]["ci95_low"].is_number());
    assert!(rep["throughput_ci95"]["ci95_high"].is_number());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn provenance_validator_rejects_missing_controls_or_fabricated_perf() {
    let mut bad = serde_json::json!({
        "provenance": {
            "os": "Darwin",
            "kernel": "25.6.0",
            "arch": "arm64",
            "cpu_model": "Apple M",
            "rustc_version": "rustc 1.100.0",
            "cpu_pinning": "",
            "frequency_governor": "uncontrolled",
            "flush_policy": "F_FULLFSYNC",
            "durability_class": "non-durable",
            "perf_counters": { "available": false, "reason": "unsupported_host_not_linux" }
        }
    });
    assert!(
        validate_provenance(&bad).is_err(),
        "empty cpu_pinning must be rejected"
    );

    if !cfg!(target_os = "linux") {
        bad["provenance"]["cpu_pinning"] = serde_json::json!("unpinned");
        bad["provenance"]["perf_counters"]["available"] = serde_json::json!(true);
        assert!(
            validate_provenance(&bad).is_err(),
            "fabricated perf_counters.available=true on non-Linux must be rejected"
        );
    }
}

#[test]
fn run_benchmarks_script_requires_output_flag() {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/run_benchmarks.sh");
    let out = Command::new("bash")
        .arg(&script)
        .output()
        .expect("invoke run_benchmarks.sh without --output");
    assert!(
        !out.status.success(),
        "run_benchmarks.sh without --output must exit nonzero"
    );
}
