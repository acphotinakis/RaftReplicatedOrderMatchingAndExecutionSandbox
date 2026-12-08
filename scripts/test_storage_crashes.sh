#!/usr/bin/env bash
set -euo pipefail

export PATH="/opt/homebrew/bin:$HOME/.cargo/bin:$PATH"

SEED="1"
OUTPUT_DIR=""

while [[ $# -gt 0 ]]; do
    case "$1" in
        --seed)
            SEED="${2:-}"
            shift 2
            ;;
        --output)
            OUTPUT_DIR="${2:-}"
            shift 2
            ;;
        *)
            echo "Unknown argument: $1" >&2
            exit 2
            ;;
    esac
done

if [[ -z "$OUTPUT_DIR" ]]; then
    echo "Usage: $0 --seed <N> --output <DIR>" >&2
    exit 2
fi

mkdir -p "$OUTPUT_DIR"
rm -f "$OUTPUT_DIR"/*.log "$OUTPUT_DIR/manifest.txt"

export RROMES_CRASH_HISTORY_DIR="$OUTPUT_DIR"
export RROMES_CRASH_SEED="$SEED"

cargo test --test storage_crashes

EXPECTED_SCENARIOS=(
    "F03_append_before_sync"
    "F03_F13_torn_tail"
    "sync_failpoint_error"
    "truncate_failpoint_crash"
    "rename_failpoint_hardstate"
    "F16_mid_log_corruption"
    "platform_durability_label"
)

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
    echo "seed=$SEED"
    echo "os=$OS_NAME"
    echo "sync_primitive=$SYNC_PRIMITIVE"
    echo "durability_label=$DURABILITY_LABEL"
    echo "scenarios_verified=${#EXPECTED_SCENARIOS[@]}"
} > "$OUTPUT_DIR/manifest.txt"

for scenario in "${EXPECTED_SCENARIOS[@]}"; do
    log_file="$OUTPUT_DIR/${scenario}.log"
    if [[ ! -s "$log_file" ]]; then
        echo "ERROR: missing or empty crash history for scenario $scenario ($log_file)" >&2
        exit 1
    fi
    echo "verified=$scenario" >> "$OUTPUT_DIR/manifest.txt"
done

echo "All ${#EXPECTED_SCENARIOS[@]} storage crash scenarios verified (durability=$DURABILITY_LABEL, output=$OUTPUT_DIR)."
