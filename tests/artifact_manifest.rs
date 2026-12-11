//! Integration tests for `artifact-validation` artifact manifest schema validation
//! (`experiments.md` §8) and `scripts/verify_artifacts.sh`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use rromes::common::types::sha256;
use serde_json::{Value, json};

fn script_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/verify_artifacts.sh")
}

fn temp_dir(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rromes_m07_t03_{}_{}", label, std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn hex_sha256(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let digest = sha256(bytes);
    let mut s = String::with_capacity(64);
    for b in digest {
        s.push(HEX[(b >> 4) as usize] as char);
        s.push(HEX[(b & 0x0f) as usize] as char);
    }
    s
}

fn sample_manifest(artifact_path: &Path, artifact_sha: &str) -> Value {
    let dummy_sha = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    json!({
        "run_id": "run-test-artifact-validation",
        "schema_version": "2.0.0",
        "git_commit": "03da5a3",
        "git_dirty": false,
        "host_arch": "arm64",
        "config": {
            "storage_mode": "DurableWAL",
            "sync_primitive": "F_FULLFSYNC",
            "durability_class": "non-durable"
        },
        "config_files": {
            "config/cluster.toml": { "sha256": dummy_sha }
        },
        "workload": {
            "manifest_sha256": dummy_sha
        },
        "experiment": {
            "scenario_id": "F01-F16",
            "seed": "42"
        },
        "environment": {
            "os": "Darwin 25.6.0",
            "rustc_version": "rustc 1.100.0"
        },
        "artifacts": [
            {
                "path": artifact_path.display().to_string(),
                "sha256": artifact_sha,
                "revision": "03da5a3",
                "kind": "log"
            }
        ],
        "validation": {
            "verdict": "PASS"
        }
    })
}

fn write_manifest(path: &Path, val: &Value) {
    let raw = serde_json::to_string_pretty(val).expect("serialize manifest");
    fs::write(path, raw).expect("write manifest");
}

#[test]
fn verify_artifacts_passes_valid_manifest_with_positional_and_flag_cli() {
    let dir = temp_dir("valid");
    let art_path = dir.join("sample.log");
    let content = b"scenario=F01 verdict=PASS\n";
    fs::write(&art_path, content).expect("write artifact");
    let art_sha = hex_sha256(content);

    let manifest_path = dir.join("manifest.json");
    write_manifest(&manifest_path, &sample_manifest(&art_path, &art_sha));

    let pos_out = Command::new("bash")
        .arg(script_path())
        .arg(&manifest_path)
        .output()
        .expect("run positional");
    assert!(
        pos_out.status.success(),
        "positional invocation failed: {}",
        String::from_utf8_lossy(&pos_out.stderr)
    );

    let flag_out = Command::new("bash")
        .arg(script_path())
        .arg("--manifest")
        .arg(&manifest_path)
        .output()
        .expect("run --manifest");
    assert!(
        flag_out.status.success(),
        "--manifest invocation failed: {}",
        String::from_utf8_lossy(&flag_out.stderr)
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn verify_artifacts_rejects_missing_required_keys() {
    let dir = temp_dir("missing_keys");
    let art_path = dir.join("sample.log");
    let content = b"ok\n";
    fs::write(&art_path, content).expect("write artifact");
    let art_sha = hex_sha256(content);

    let base = sample_manifest(&art_path, &art_sha);
    for top_key in [
        "host_arch",
        "git_dirty",
        "config",
        "config_files",
        "workload",
        "experiment",
        "environment",
        "artifacts",
        "validation",
    ] {
        let mut mutated = base.clone();
        mutated.as_object_mut().expect("obj").remove(top_key);
        let m_path = dir.join(format!("missing_{top_key}.json"));
        write_manifest(&m_path, &mutated);
        let status = Command::new("bash")
            .arg(script_path())
            .arg(&m_path)
            .status()
            .expect("run verify_artifacts");
        assert!(!status.success(), "manifest missing '{top_key}' must fail");
    }

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn verify_artifacts_rejects_sha256_mismatch_and_missing_or_empty_artifact() {
    let dir = temp_dir("sha_mismatch");
    let art_path = dir.join("sample.log");
    let content = b"original content\n";
    fs::write(&art_path, content).expect("write artifact");
    let art_sha = hex_sha256(content);

    let manifest_path = dir.join("manifest.json");
    write_manifest(&manifest_path, &sample_manifest(&art_path, &art_sha));

    // Mutate artifact bytes -> sha256 mismatch.
    fs::write(&art_path, b"tampered content\n").expect("tamper artifact");
    let mismatch = Command::new("bash")
        .arg(script_path())
        .arg(&manifest_path)
        .status()
        .expect("run verify_artifacts");
    assert!(!mismatch.success(), "sha256 mismatch must fail");

    // Empty artifact -> fail.
    fs::write(&art_path, b"").expect("empty artifact");
    let empty_sha = hex_sha256(b"");
    write_manifest(&manifest_path, &sample_manifest(&art_path, &empty_sha));
    let empty_res = Command::new("bash")
        .arg(script_path())
        .arg(&manifest_path)
        .status()
        .expect("run verify_artifacts");
    assert!(!empty_res.success(), "empty artifact must fail");

    // Missing artifact -> fail.
    let _ = fs::remove_file(&art_path);
    let missing_res = Command::new("bash")
        .arg(script_path())
        .arg(&manifest_path)
        .status()
        .expect("run verify_artifacts");
    assert!(!missing_res.success(), "missing artifact must fail");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn verify_artifacts_rejects_non_pass_verdict_and_invalid_durability_class() {
    let dir = temp_dir("bad_verdict");
    let art_path = dir.join("sample.log");
    let content = b"ok\n";
    fs::write(&art_path, content).expect("write artifact");
    let art_sha = hex_sha256(content);

    let mut bad_verdict = sample_manifest(&art_path, &art_sha);
    bad_verdict["validation"]["verdict"] = json!("FAIL");
    let m1 = dir.join("fail_verdict.json");
    write_manifest(&m1, &bad_verdict);
    assert!(
        !Command::new("bash")
            .arg(script_path())
            .arg(&m1)
            .status()
            .expect("run")
            .success(),
        "FAIL verdict must exit nonzero"
    );

    let mut bad_durability = sample_manifest(&art_path, &art_sha);
    bad_durability["config"]["durability_class"] = json!("mostly-durable");
    let m2 = dir.join("bad_durability.json");
    write_manifest(&m2, &bad_durability);
    assert!(
        !Command::new("bash")
            .arg(script_path())
            .arg(&m2)
            .status()
            .expect("run")
            .success(),
        "invalid durability_class must exit nonzero"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn verify_artifacts_requires_manifest_argument_and_does_not_create_files() {
    let no_args = Command::new("bash")
        .arg(script_path())
        .status()
        .expect("run without args");
    assert!(!no_args.success(), "missing manifest arg must exit nonzero");

    let dir = temp_dir("no_create");
    let missing = dir.join("nonexistent_manifest.json");
    let res = Command::new("bash")
        .arg(script_path())
        .arg(&missing)
        .status()
        .expect("run with nonexistent manifest");
    assert!(!res.success(), "nonexistent manifest must fail");
    assert!(
        !missing.exists(),
        "verify_artifacts.sh must not create manifest files"
    );
    let _ = fs::remove_dir_all(&dir);
}
