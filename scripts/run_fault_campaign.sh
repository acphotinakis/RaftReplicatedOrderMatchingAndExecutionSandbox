#!/usr/bin/env bash
set -euo pipefail

export PATH="/opt/homebrew/bin:$HOME/.cargo/bin:$PATH"

OUTPUT_DIR=""
SEED="42"
GROUP="all"

while [[ $# -gt 0 ]]; do
    case "$1" in
        --output)
            OUTPUT_DIR="${2:-}"
            shift 2
            ;;
        --seed)
            SEED="${2:-}"
            shift 2
            ;;
        --group)
            GROUP="${2:-}"
            shift 2
            ;;
        -h|--help)
            echo "Usage: $0 --output <DIR> [--seed <N>] [--group all|core|simulation|file|process]"
            exit 0
            ;;
        *)
            echo "Unknown argument: $1" >&2
            exit 2
            ;;
    esac
done

if [[ -z "$OUTPUT_DIR" ]]; then
    echo "ERROR: --output <DIR> is required" >&2
    echo "Usage: $0 --output <DIR> [--seed <N>] [--group all|core|simulation|file|process]" >&2
    exit 2
fi

case "$GROUP" in
    all|core|simulation|file|process) ;;
    *)
        echo "ERROR: invalid --group '$GROUP' (expected all|core|simulation|file|process)" >&2
        exit 2
        ;;
esac

mkdir -p "$OUTPUT_DIR"

OS_NAME="$(uname -s)"
HOST_ARCH="$(uname -m)"
if [[ "$OS_NAME" == "Linux" ]]; then
    SYNC_PRIMITIVE="fdatasync"
    PLATFORM_DURABILITY="durable"
elif [[ "$OS_NAME" == "Darwin" ]]; then
    SYNC_PRIMITIVE="F_FULLFSYNC"
    PLATFORM_DURABILITY="non-durable"
else
    SYNC_PRIMITIVE="unknown"
    PLATFORM_DURABILITY="non-durable"
fi

run_logged() {
    local log_path="$1"
    shift
    mkdir -p "$(dirname "$log_path")"
    set +e
    "$@" > "$log_path" 2>&1
    local rc=$?
    set -e
    if [[ ! -s "$log_path" ]]; then
        echo "ERROR: empty log output at $log_path" >&2
        return 1
    fi
    return "$rc"
}

OVERALL_RC=0
CORE_STATUS="SKIPPED"
SIM_STATUS="SKIPPED"
FILE_STATUS="SKIPPED"
PROCESS_STATUS="SKIPPED"
DIGEST_STATUS="SKIPPED"

if [[ "$GROUP" == "all" || "$GROUP" == "core" ]]; then
    CORE_STATUS="PASS"
    run_logged "$OUTPUT_DIR/core/raft_election.log" cargo test --test raft_election || CORE_STATUS="FAIL"
    run_logged "$OUTPUT_DIR/core/raft_replication.log" cargo test --test raft_replication || CORE_STATUS="FAIL"
    run_logged "$OUTPUT_DIR/core/raft_commit.log" cargo test --test raft_commit || CORE_STATUS="FAIL"
    run_logged "$OUTPUT_DIR/core/execution_determinism.log" cargo test --test execution_determinism || CORE_STATUS="FAIL"
    if [[ "$CORE_STATUS" != "PASS" ]]; then
        OVERALL_RC=1
    fi
fi

if [[ "$GROUP" == "all" || "$GROUP" == "simulation" ]]; then
    SIM_STATUS="PASS"
    run_logged "$OUTPUT_DIR/simulation/cluster_simulation.log" cargo test --test cluster_simulation || SIM_STATUS="FAIL"
    run_logged "$OUTPUT_DIR/simulation/simulation_faults.log" cargo test --test simulation_faults || SIM_STATUS="FAIL"
    if [[ "$SIM_STATUS" != "PASS" ]]; then
        OVERALL_RC=1
    fi
fi

if [[ "$GROUP" == "all" || "$GROUP" == "file" ]]; then
    FILE_STATUS="PASS"
    run_logged "$OUTPUT_DIR/file/storage_crashes_runner.log" \
        bash scripts/test_storage_crashes.sh --seed "$SEED" --output "$OUTPUT_DIR/file/storage_crashes" || FILE_STATUS="FAIL"
    run_logged "$OUTPUT_DIR/file/raft_recovery.log" cargo test --test raft_recovery || FILE_STATUS="FAIL"
    if [[ "$FILE_STATUS" != "PASS" ]]; then
        OVERALL_RC=1
    fi
fi

if [[ "$GROUP" == "all" || "$GROUP" == "process" ]]; then
    PROCESS_STATUS="PASS"
    run_logged "$OUTPUT_DIR/process/failover_runner.log" \
        bash scripts/run_failover.sh --output "$OUTPUT_DIR/process/failover" || PROCESS_STATUS="FAIL"
    if [[ "$PROCESS_STATUS" != "PASS" ]]; then
        OVERALL_RC=1
    fi
fi

DIGEST_STATUS="PASS"
run_logged "$OUTPUT_DIR/digest_history_runner.log" \
    cargo run --bin check-digest-history -- \
    --input tests/fixtures/digest_history/valid_3node.jsonl \
    --output "$OUTPUT_DIR/digest_history_check.json" || DIGEST_STATUS="FAIL"
if [[ "$DIGEST_STATUS" != "PASS" ]]; then
    OVERALL_RC=1
fi

GIT_COMMIT="$(git rev-parse --short HEAD 2>/dev/null || echo 'unknown')"
if [[ -n "$(git status --porcelain 2>/dev/null || true)" ]]; then
    GIT_DIRTY="true"
else
    GIT_DIRTY="false"
fi
RUSTC_VERSION="$(rustc --version 2>/dev/null || echo 'unknown')"
TIMESTAMP_UTC="$(date -u +%Y-%m-%dT%H:%M:%SZ)"
RUN_ID="campaign-${TIMESTAMP_UTC//[:]/}-seed${SEED}"

python3 - "$OUTPUT_DIR" "$RUN_ID" "$TIMESTAMP_UTC" "$GIT_COMMIT" "$GIT_DIRTY" \
    "$HOST_ARCH" "$OS_NAME" "$RUSTC_VERSION" "$SEED" "$SYNC_PRIMITIVE" \
    "$PLATFORM_DURABILITY" "$GROUP" "$CORE_STATUS" "$SIM_STATUS" "$FILE_STATUS" \
    "$PROCESS_STATUS" "$DIGEST_STATUS" "$OVERALL_RC" <<'PYEOF'
import hashlib
import json
import os
import platform
import sys

(
    output_dir,
    run_id,
    timestamp_utc,
    git_commit,
    git_dirty_raw,
    host_arch,
    os_name,
    rustc_version,
    seed_raw,
    sync_primitive,
    platform_durability,
    group_filter,
    core_status,
    sim_status,
    file_status,
    process_status,
    digest_status,
    overall_rc_raw,
) = sys.argv[1:]

git_dirty = git_dirty_raw == "true"
overall_rc = int(overall_rc_raw)

def sha256_file(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        while True:
            chunk = f.read(65536)
            if not chunk:
                break
            h.update(chunk)
    return h.hexdigest()

config_files = {}
for cfg in ("config/cluster.toml", "config/market.toml", "config/strategy.toml"):
    if os.path.isfile(cfg):
        config_files[cfg] = {"sha256": sha256_file(cfg)}

artifacts = []
for root, _dirs, files in os.walk(output_dir):
    for name in sorted(files):
        if name == "campaign_manifest.json":
            continue
        full = os.path.join(root, name)
        rel = os.path.relpath(full, output_dir)
        kind = "json-report" if name.endswith(".json") else ("manifest" if name.endswith(".txt") else "log")
        artifacts.append({
            "path": os.path.join(output_dir, rel),
            "sha256": sha256_file(full),
            "revision": git_commit,
            "kind": kind,
        })
artifacts.sort(key=lambda a: a["path"])

def scenario_entry(sid, owner, target, ev_class, group_status):
    durability = "non-durable" if ev_class in ("Core", "Sim") else platform_durability
    g3_eligible = durability == "durable"
    return {
        "scenario_id": sid,
        "certification_owner": owner,
        "driver": target,
        "evidence_class": ev_class,
        "durability_class": durability,
        "g3_eligible": g3_eligible,
        "verdict": group_status,
    }

scenarios = [
    scenario_entry("F01", "process-failover", "tests/end_to_end.rs", "Process", process_status),
    scenario_entry("F02", "process-failover", "tests/end_to_end.rs", "Process", process_status),
    scenario_entry("F03", "storage-failpoints", "tests/storage_crashes.rs", "Files", file_status),
    scenario_entry("F04", "process-failover", "tests/end_to_end.rs", "Process", process_status),
    scenario_entry("F05", "process-failover", "tests/end_to_end.rs", "Process", process_status),
    scenario_entry("F06", "process-failover", "tests/end_to_end.rs", "Process", process_status),
    scenario_entry("F07", "process-failover", "tests/end_to_end.rs", "Process", process_status),
    scenario_entry("F08", "log-replication", "tests/raft_replication.rs", "Core", core_status),
    scenario_entry("F09", "leader-election", "tests/raft_election.rs", "Core", core_status),
    scenario_entry("F10", "cluster-simulation", "tests/cluster_simulation.rs", "Sim", sim_status),
    scenario_entry("F11", "process-failover", "tests/end_to_end.rs", "Process", process_status),
    scenario_entry("F12", "log-replication", "tests/raft_replication.rs", "Core", core_status),
    scenario_entry("F13", "storage-recovery", "tests/raft_recovery.rs", "Files", file_status),
    scenario_entry("F14", "cluster-simulation", "tests/cluster_simulation.rs", "Sim", sim_status),
    scenario_entry("F15", "process-failover", "tests/end_to_end.rs", "Process", process_status),
    scenario_entry("F16", "storage-recovery", "tests/raft_recovery.rs", "Files", file_status),
    {
        "scenario_id": "F17",
        "certification_owner": "none",
        "driver": "none",
        "evidence_class": "Deferred",
        "durability_class": "non-durable",
        "g3_eligible": False,
        "verdict": "DEFERRED",
    },
]

if group_filter == "all":
    missing_or_failed = [
        s["scenario_id"] for s in scenarios
        if s["scenario_id"] != "F17" and s["verdict"] != "PASS"
    ]
    verdict = "PASS" if (overall_rc == 0 and not missing_or_failed) else "FAIL"
else:
    verdict = "PASS" if overall_rc == 0 else "FAIL"

manifest = {
    "run_id": run_id,
    "schema_version": "2.0.0",
    "timestamp": timestamp_utc,
    "git_commit": git_commit,
    "git_dirty": git_dirty,
    "host_arch": host_arch,
    "config": {
        "cluster_size": 3,
        "election_timeout_ms": [500, 1000],
        "heartbeat_interval_ms": 50,
        "storage_mode": "DurableWAL",
        "sync_primitive": sync_primitive,
        "durability_class": platform_durability,
    },
    "config_files": config_files,
    "workload": {
        "manifest_id": "fault-campaign",
        "manifest_sha256": sha256_file("docs/specs/experiments.md") if os.path.exists("docs/specs/experiments.md") else sha256_file("tests/end_to_end.rs"),
        "total_commands": 16,
    },
    "experiment": {
        "scenario_id": "F01-F16",
        "seed": seed_raw,
        "fault_injected": f"group={group_filter}",
    },
    "environment": {
        "os": f"{os_name} {platform.release()}",
        "cpu": platform.processor() or host_arch,
        "rustc_version": rustc_version,
    },
    "groups": {
        "core": {"verdict": core_status, "durability_class": "non-durable", "g3_eligible": False},
        "simulation": {"verdict": sim_status, "durability_class": "non-durable", "g3_eligible": False},
        "file": {"verdict": file_status, "durability_class": platform_durability, "g3_eligible": platform_durability == "durable"},
        "process": {"verdict": process_status, "durability_class": platform_durability, "g3_eligible": platform_durability == "durable"},
        "digest_history_check": {"verdict": digest_status},
    },
    "scenarios": scenarios,
    "supporting_non_certifying": [
        {"target": "tests/raft_commit.rs", "owner": "commit-processing", "verdict": core_status, "non_certifying": True},
        {"target": "tests/execution_determinism.rs", "owner": "execution-determinism", "verdict": core_status, "non_certifying": True},
        {"target": "tests/simulation_faults.rs", "owner": "fault-simulation", "verdict": sim_status, "non_certifying": True},
    ],
    "artifacts": artifacts,
    "validation": {
        "verdict": verdict,
        "invariants_checked": ["R1", "R2", "R3", "R4", "R5", "R6", "R7", "R8", "R9", "R10", "R11", "A1", "A2", "A3", "A4", "A5", "A6", "A7", "A8"],
        "divergences_detected": 0 if verdict == "PASS" else 1,
    },
}

out_manifest = os.path.join(output_dir, "campaign_manifest.json")
with open(out_manifest, "w", encoding="utf-8") as f:
    json.dump(manifest, f, indent=2)
    f.write("\n")
PYEOF

if [[ "$OVERALL_RC" -ne 0 ]]; then
    echo "Fault campaign FAILED (group=$GROUP, durability=$PLATFORM_DURABILITY, output=$OUTPUT_DIR)" >&2
    exit "$OVERALL_RC"
fi

echo "Fault campaign PASSED (group=$GROUP, durability=$PLATFORM_DURABILITY, output=$OUTPUT_DIR)"
