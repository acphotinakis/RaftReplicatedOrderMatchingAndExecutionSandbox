#!/usr/bin/env bash
set -euo pipefail

export PATH="/opt/homebrew/bin:$HOME/.cargo/bin:$PATH"

BASELINE_DIR="results/baseline_2026-12-10"
BAR_COUNTS="250 1000 2500 5000 10000"
MODES="memory-only durable"
FORCE="false"

while [[ $# -gt 0 ]]; do
    case "$1" in
        --baseline-dir)
            BASELINE_DIR="${2:-}"
            shift 2
            ;;
        --bars)
            BAR_COUNTS="${2:-}"
            shift 2
            ;;
        --modes)
            MODES="${2:-}"
            shift 2
            ;;
        --force)
            FORCE="true"
            shift
            ;;
        -h|--help)
            echo "Usage: $0 [--baseline-dir DIR] [--bars \"250 1000 2500 5000 10000\"] [--modes \"memory-only durable\"] [--force]"
            exit 0
            ;;
        *)
            BASELINE_DIR="$1"
            shift
            ;;
    esac
done

BIN="target/release/raft_replicated_order_matching_and_execution_sandbox"
CHECK_BIN="target/release/check-digest-history"

ACTIVE_CLUSTER_PID=""
cleanup() {
    if [[ -n "$ACTIVE_CLUSTER_PID" ]] && kill -0 "$ACTIVE_CLUSTER_PID" 2>/dev/null; then
        kill -TERM "$ACTIVE_CLUSTER_PID" 2>/dev/null || true
        wait "$ACTIVE_CLUSTER_PID" 2>/dev/null || true
    fi
}
trap cleanup EXIT INT TERM

echo "=== [1/4] Building release binaries ==="
cargo build --release --bin raft_replicated_order_matching_and_execution_sandbox --bin check-digest-history

mkdir -p runtime/replay results/seed_sensitivity results/replay results/figures
rmdir results/logs results/metrics results/validation 2>/dev/null || true

echo "=== [2/4] Baseline run ($BASELINE_DIR) ==="
if [[ ! -d "$BASELINE_DIR" || "$FORCE" == "true" ]]; then
    if [[ -d "results/run_2026-12-10" && "$BASELINE_DIR" == "results/baseline_2026-12-10" && "$FORCE" != "true" ]]; then
        mv results/run_2026-12-10 "$BASELINE_DIR"
        echo "Moved results/run_2026-12-10 -> $BASELINE_DIR"
    else
        bash scripts/run_all.sh "$BASELINE_DIR"
    fi
else
    echo "Using existing baseline directory: $BASELINE_DIR"
fi

echo "=== [3/4] Multi-seed fault-campaign sensitivity checks ==="
for seed in 7 99; do
    out_dir="results/seed_sensitivity/seed_${seed}"
    if [[ -f "$out_dir/campaign_manifest.json" && "$FORCE" != "true" ]]; then
        echo "--- Skipping existing fault campaign (seed=$seed) in $out_dir ---"
        continue
    fi
    rm -rf "$out_dir"
    echo "--- Running fault campaign (seed=$seed) -> $out_dir ---"
    bash scripts/run_fault_campaign.sh --seed "$seed" --output "$out_dir"
done

run_replay_case() {
    local name="$1"
    local durability="$2"
    local max_bars="$3"

    local rt_dir="runtime/replay/${name}"
    local driver_log="runtime/replay/${name}_cluster.log"
    local replay_log="results/replay/${name}.log"
    local digest_json="results/replay/${name}_digest_check.json"

    if [[ "$FORCE" != "true" && -f "$replay_log" && -f "$digest_json" ]] && grep -q '"PASS"' "$digest_json" 2>/dev/null; then
        echo "--- Skipping completed replay case: $name ---"
        return 0
    fi

    echo "--- Replay case: $name (durability=$durability, max_bars=$max_bars) ---"
    rm -rf "$rt_dir" "$driver_log"

    bash scripts/run_cluster.sh \
        --runtime-dir "$rt_dir" \
        --durability "$durability" \
        --bin "$BIN" \
        --quiet \
        > "$driver_log" 2>&1 &
    ACTIVE_CLUSTER_PID=$!

    local deadline=$((SECONDS + 20))
    local ready="false"
    while [[ $SECONDS -lt $deadline ]]; do
        if ! kill -0 "$ACTIVE_CLUSTER_PID" 2>/dev/null; then
            echo "ERROR: cluster driver exited early for $name; log:" >&2
            cat "$driver_log" >&2 || true
            exit 1
        fi
        if grep -q "3-node cluster running" "$driver_log" 2>/dev/null && [[ -f "$rt_dir/cluster.toml" ]]; then
            ready="true"
            break
        fi
        sleep 0.1
    done

    if [[ "$ready" != "true" ]]; then
        echo "ERROR: timed out waiting for cluster $name" >&2
        cat "$driver_log" >&2 || true
        exit 1
    fi

    # Wait for initial leader election + Noop commit before starting lockstep replay
    local elected="false"
    local elect_deadline=$((SECONDS + 15))
    while [[ $SECONDS -lt $elect_deadline ]]; do
        if grep -q "entry=Noop outcome=Success" "$rt_dir"/node-*.log 2>/dev/null; then
            elected="true"
            break
        fi
        sleep 0.1
    done
    if [[ "$elected" != "true" ]]; then
        echo "ERROR: timed out waiting for initial leader election in $name" >&2
        cat "$rt_dir"/node-*.log >&2 || true
        exit 1
    fi

    set +e
    /usr/bin/time -p "$BIN" replay \
        --cluster-config "$rt_dir/cluster.toml" \
        --max-bars "$max_bars" \
        2>&1 | tee "$replay_log"
    local replay_rc=${PIPESTATUS[0]}
    set -e

    kill -TERM "$ACTIVE_CLUSTER_PID" 2>/dev/null || true
    wait "$ACTIVE_CLUSTER_PID" 2>/dev/null || true
    ACTIVE_CLUSTER_PID=""

    if [[ $replay_rc -ne 0 ]]; then
        echo "ERROR: replay failed for $name (exit $replay_rc)" >&2
        exit "$replay_rc"
    fi

    "$CHECK_BIN" \
        --input "$rt_dir/node-1/digest-1.log" \
                "$rt_dir/node-2/digest-1.log" \
                "$rt_dir/node-3/digest-1.log" \
        --output "$digest_json"
}

echo "=== [4/4] Running replay scaling matrix (bars=[$BAR_COUNTS], modes=[$MODES]) ==="
for mode in $MODES; do
    mode_prefix="${mode//-/_}"
    for bars in $BAR_COUNTS; do
        run_replay_case "${mode_prefix}_bars${bars}" "$mode" "$bars"
    done
done

echo ""
echo "DONE! Experiment artifacts stored under:"
echo "  - $BASELINE_DIR"
echo "  - results/seed_sensitivity/{seed_7,seed_99}"
echo "  - results/replay/"
echo "  - runtime/replay/"
echo "  - results/figures/ (run bash scripts/generate_figures.sh to refresh plots)"
