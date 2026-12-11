//! Integration tests for `fault-campaign` offline common-index digest history checker
//! and fault campaign CLI contracts (`experiments.md` §7.2, §8, §9.1).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

fn checker_bin() -> &'static str {
    env!("CARGO_BIN_EXE_check-digest-history")
}

fn fixture_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/digest_history")
        .join(name)
}

fn campaign_script_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/run_fault_campaign.sh")
}

fn temp_dir(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rromes_m07_t01_{}_{}", label, std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn run_checker(input: &Path, output: &Path) -> (std::process::ExitStatus, Value) {
    let status = Command::new(checker_bin())
        .arg("--input")
        .arg(input)
        .arg("--output")
        .arg(output)
        .status()
        .expect("invoke check-digest-history");
    let raw = fs::read_to_string(output).expect("read checker output JSON");
    let parsed: Value = serde_json::from_str(&raw).expect("parse checker output JSON");
    (status, parsed)
}

#[test]
fn check_digest_history_cli_help_and_valid_fixture_pass() {
    let help_out = Command::new(checker_bin())
        .arg("--help")
        .output()
        .expect("run --help");
    assert!(
        help_out.status.success(),
        "--help must exit 0: {}",
        String::from_utf8_lossy(&help_out.stderr)
    );

    let dir = temp_dir("valid");
    let out_path = dir.join("report.json");
    let (status, report) = run_checker(&fixture_path("valid_3node.jsonl"), &out_path);
    assert!(status.success(), "valid 3-node history must pass: {report}");
    assert_eq!(report["verdict"], "PASS");
    assert_eq!(report["max_common_index"], 4);
    assert_eq!(report["common_indexes_checked"], 4);
    assert_eq!(report["violations"].as_array().map_or(1, Vec::len), 0);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn check_digest_history_rejects_missing_internal_index() {
    let dir = temp_dir("missing_idx");
    let out_path = dir.join("report.json");
    let (status, report) = run_checker(&fixture_path("missing_internal_index.jsonl"), &out_path);
    assert!(!status.success(), "missing internal index must fail");
    assert_eq!(report["verdict"], "FAIL");

    let violations = report["violations"].as_array().expect("violations array");
    assert!(
        violations.iter().any(|v| {
            v["kind"] == "missing_index"
                && v["node"] == 2
                && v["expected_index"] == 3
                && v["actual_index"] == 4
        }),
        "expected missing_index violation for node 2 (expected 3, got 4), got: {report}"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn check_digest_history_rejects_same_index_term_and_log_mismatches() {
    let dir = temp_dir("term_log");

    let term_out = dir.join("term_report.json");
    let (term_status, term_report) = run_checker(&fixture_path("term_mismatch.jsonl"), &term_out);
    assert!(!term_status.success(), "term mismatch must fail");
    assert_eq!(term_report["verdict"], "FAIL");
    assert!(
        term_report["violations"]
            .as_array()
            .expect("violations")
            .iter()
            .any(|v| v["kind"] == "term_mismatch" && v["index"] == 2),
        "expected term_mismatch at index 2, got: {term_report}"
    );

    let log_out = dir.join("log_report.json");
    let (log_status, log_report) = run_checker(&fixture_path("log_mismatch.jsonl"), &log_out);
    assert!(!log_status.success(), "log digest mismatch must fail");
    assert_eq!(log_report["verdict"], "FAIL");
    assert!(
        log_report["violations"]
            .as_array()
            .expect("violations")
            .iter()
            .any(|v| v["kind"] == "log_digest_mismatch" && v["index"] == 2),
        "expected log_digest_mismatch at index 2, got: {log_report}"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn check_digest_history_rejects_equal_final_hashes_hiding_earlier_mismatch() {
    let dir = temp_dir("equal_final");
    let out_path = dir.join("report.json");
    let (status, report) = run_checker(
        &fixture_path("equal_final_earlier_mismatch.jsonl"),
        &out_path,
    );
    assert!(
        !status.success(),
        "equal final hashes must not hide earlier mismatch at index 2"
    );
    assert_eq!(report["verdict"], "FAIL");

    let violations = report["violations"].as_array().expect("violations array");
    assert!(
        violations
            .iter()
            .any(|v| v["kind"] == "state_digest_mismatch" && v["index"] == 2),
        "expected state_digest_mismatch at index 2, got: {report}"
    );
    assert!(
        violations
            .iter()
            .any(|v| v["kind"] == "component_digest_mismatch" && v["index"] == 2),
        "expected component_digest_mismatch at index 2, got: {report}"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn check_digest_history_rejects_component_digest_mismatch_with_matching_state_hash() {
    let dir = temp_dir("component");
    let out_path = dir.join("report.json");
    let (status, report) = run_checker(&fixture_path("component_mismatch.jsonl"), &out_path);
    assert!(!status.success(), "component mismatch must fail");
    assert_eq!(report["verdict"], "FAIL");

    let violations = report["violations"].as_array().expect("violations array");
    assert!(
        violations.iter().any(|v| {
            v["kind"] == "component_digest_mismatch"
                && v["index"] == 2
                && v["detail"]
                    .as_str()
                    .is_some_and(|d| d.contains("portfolio"))
        }),
        "expected component_digest_mismatch for portfolio at index 2, got: {report}"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn check_digest_history_rejects_single_stream_and_empty_input() {
    let dir = temp_dir("single_empty");

    // Single-node input must not vacuously pass.
    let single_in = dir.join("single.jsonl");
    let valid_raw =
        fs::read_to_string(fixture_path("valid_3node.jsonl")).expect("read valid fixture");
    let single_lines: String = valid_raw
        .lines()
        .filter(|l| l.contains("\"node\":1"))
        .map(|l| format!("{l}\n"))
        .collect();
    fs::write(&single_in, single_lines).expect("write single.jsonl");

    let single_out = dir.join("single_report.json");
    let (single_status, single_report) = run_checker(&single_in, &single_out);
    assert!(!single_status.success(), "single-stream input must fail");
    assert_eq!(single_report["verdict"], "FAIL");
    assert!(
        single_report["violations"]
            .as_array()
            .expect("violations")
            .iter()
            .any(|v| v["kind"] == "insufficient_streams"),
        "expected insufficient_streams violation, got: {single_report}"
    );

    // Empty input must fail nonzero.
    let empty_in = dir.join("empty.jsonl");
    fs::write(&empty_in, "").expect("write empty.jsonl");
    let empty_out = dir.join("empty_report.json");
    let empty_status = Command::new(checker_bin())
        .arg("--input")
        .arg(&empty_in)
        .arg("--output")
        .arg(&empty_out)
        .status()
        .expect("run checker on empty file");
    assert!(!empty_status.success(), "empty input must exit nonzero");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn run_fault_campaign_script_requires_output_and_rejects_invalid_group() {
    let script = campaign_script_path();

    let missing_out = Command::new("bash")
        .arg(&script)
        .output()
        .expect("run script without --output");
    assert!(
        !missing_out.status.success(),
        "run_fault_campaign.sh without --output must exit nonzero"
    );

    let dir = temp_dir("invalid_group");
    let bad_group = Command::new("bash")
        .arg(&script)
        .arg("--output")
        .arg(&dir)
        .arg("--group")
        .arg("nonexistent")
        .output()
        .expect("run script with invalid --group");
    assert!(
        !bad_group.status.success(),
        "run_fault_campaign.sh with invalid --group must exit nonzero"
    );

    let _ = fs::remove_dir_all(&dir);
}
