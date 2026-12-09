#!/usr/bin/env bash
set -euo pipefail

export PATH="/opt/homebrew/bin:$HOME/.cargo/bin:$PATH"

OUT_DIR="${1:-./output/full_run}"
mkdir -p "$OUT_DIR"

echo "=== [1/5] Building binaries ==="
cargo build --bin raft_replicated_order_matching_and_execution_sandbox --bin check-digest-history

echo "=== [2/5] Running 3-node cluster smoke & initialization ==="
bash scripts/run_cluster.sh --runtime-dir "$OUT_DIR/cluster_runtime" --smoke

echo "=== [3/5] Running real-process failover suite (F01,F02,F04,F05,F06,F07,F11,F15) ==="
bash scripts/run_failover.sh --output "$OUT_DIR/failover"

echo "=== [4/5] Running full correctness campaign (F01-F16) ==="
bash scripts/run_fault_campaign.sh --output "$OUT_DIR/correctness"

echo "=== [5/5] Running controlled performance baselines (B1-B4) ==="
bash scripts/run_benchmarks.sh --output "$OUT_DIR/benchmarks"

echo "=== Verifying checked-in evidence manifest ==="
bash scripts/verify_artifacts.sh \
  --manifest docs/milestones/m07-evaluation/tasks/m07-t03-report/evidence/manifest.json

echo ""
echo "DONE! All outputs generated under: $OUT_DIR"
