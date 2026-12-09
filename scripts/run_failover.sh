#!/usr/bin/env bash
set -euo pipefail

export PATH="/opt/homebrew/bin:$HOME/.cargo/bin:$PATH"

OUTPUT_DIR=""
SCENARIO="ALL"
TIMEOUT_SECS="30"

while [[ $# -gt 0 ]]; do
    case "$1" in
        --output|--evidence-dir)
            OUTPUT_DIR="${2:-}"
            shift 2
            ;;
        --scenario)
            SCENARIO="${2:-}"
            shift 2
            ;;
        --timeout)
            TIMEOUT_SECS="${2:-}"
            shift 2
            ;;
        *)
            echo "Unknown argument: $1" >&2
            exit 2
            ;;
    esac
done

if [[ -z "$OUTPUT_DIR" ]]; then
    echo "Usage: $0 --output <DIR> [--scenario ALL|F01|F02|F04|F05|F06|F07|F11|F15] [--timeout SECS]" >&2
    exit 2
fi

mkdir -p "$OUTPUT_DIR"

TMP_ROOT="$(mktemp -d "${TMPDIR:-/tmp}/rromes_failover.XXXXXX")"
cleanup() {
    rm -rf "$TMP_ROOT"
}
trap cleanup EXIT INT TERM

# 1. Exercise real 3-process lifecycle & dynamic port allocation & PID cleanup.
./scripts/run_cluster.sh \
    --runtime-dir "$TMP_ROOT/cluster" \
    --durability durable \
    --smoke \
    --timeout "$TIMEOUT_SECS" \
    > "$OUTPUT_DIR/cluster_smoke.log" 2>&1

# Confirm no leaked child PIDs remain after run_cluster.sh exit.
for pid_file in "$TMP_ROOT/cluster"/node-*.pid; do
    if [[ -f "$pid_file" ]]; then
        pid="$(cat "$pid_file")"
        if [[ -n "$pid" ]] && kill -0 "$pid" 2>/dev/null; then
            echo "ERROR: leaked child process $pid from $pid_file" >&2
            exit 1
        fi
    fi
done

# 2. Run end_to_end process-failover suite with explicit evidence output directory.
export RROMES_E2E_EVIDENCE_DIR="$OUTPUT_DIR"
if [[ "$SCENARIO" == "ALL" ]]; then
    if ! cargo test --test end_to_end > "$OUTPUT_DIR/end_to_end_test.log" 2>&1; then
        echo "ERROR: end_to_end test suite failed; tail of $OUTPUT_DIR/end_to_end_test.log:" >&2
        tail -n 40 "$OUTPUT_DIR/end_to_end_test.log" >&2 || true
        exit 1
    fi
    EXPECTED_LOGS=(
        "F01_golden"
        "F02_before_append"
        "F04_after_sync"
        "F05_after_majority"
        "F06_after_apply"
        "F07_response_loss"
        "F11_follower_catchup"
        "F15_cold_restart"
        "F08_F14_supporting"
    )
else
    filter="$(echo "$SCENARIO" | tr '[:upper:]' '[:lower:]')"
    if ! cargo test --test end_to_end "$filter" > "$OUTPUT_DIR/end_to_end_test.log" 2>&1; then
        echo "ERROR: end_to_end test filter '$filter' failed; tail of $OUTPUT_DIR/end_to_end_test.log:" >&2
        tail -n 40 "$OUTPUT_DIR/end_to_end_test.log" >&2 || true
        exit 1
    fi
    EXPECTED_LOGS=()
fi

for log_name in "${EXPECTED_LOGS[@]:-}"; do
    log_path="$OUTPUT_DIR/${log_name}.log"
    if [[ ! -s "$log_path" ]]; then
        echo "ERROR: missing or empty scenario evidence $log_path" >&2
        exit 1
    fi
done

OS_NAME="$(uname -s)"
if [[ "$OS_NAME" == "Linux" ]]; then
    SYNC_PRIMITIVE="linux-fdatasync-dir-fsync"
    DURABILITY_LABEL="durable"
elif [[ "$OS_NAME" == "Darwin" ]]; then
    SYNC_PRIMITIVE="macos-f-fullfsync-non-reference-platform"
    DURABILITY_LABEL="non-durable"
else
    SYNC_PRIMITIVE="non-reference-platform-sync"
    DURABILITY_LABEL="non-durable"
fi

{
    echo "scenario=$SCENARIO"
    echo "os=$OS_NAME"
    echo "sync_primitive=$SYNC_PRIMITIVE"
    echo "durability_label=$DURABILITY_LABEL"
    echo "scenarios_verified=${#EXPECTED_LOGS[@]}"
    for log_name in "${EXPECTED_LOGS[@]:-}"; do
        echo "verified=$log_name"
    done
} > "$OUTPUT_DIR/failover_manifest.txt"

echo "m06-t03 failover run complete (scenario=$SCENARIO, durability=$DURABILITY_LABEL, output=$OUTPUT_DIR)"
