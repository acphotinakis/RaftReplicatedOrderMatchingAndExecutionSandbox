#!/usr/bin/env bash
set -euo pipefail

export PATH="/opt/homebrew/bin:$HOME/.cargo/bin:$PATH"

OUTPUT_DIR=""
OPS="100"
WARMUP="20"
REPEATS="5"
SEED="42"
RATE_B1="5000"
RATE_B2="200"
RATE_B3="500"
RATE_B4="100"

while [[ $# -gt 0 ]]; do
    case "$1" in
        --output)
            OUTPUT_DIR="${2:-}"
            shift 2
            ;;
        --ops)
            OPS="${2:-}"
            shift 2
            ;;
        --warmup)
            WARMUP="${2:-}"
            shift 2
            ;;
        --repeats)
            REPEATS="${2:-}"
            shift 2
            ;;
        --seed)
            SEED="${2:-}"
            shift 2
            ;;
        -h|--help)
            echo "Usage: $0 --output <DIR> [--ops N] [--warmup N] [--repeats R] [--seed N]"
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
    echo "Usage: $0 --output <DIR> [--ops N] [--warmup N] [--repeats R] [--seed N]" >&2
    exit 2
fi

mkdir -p "$OUTPUT_DIR"

cargo bench --bench matcher -- \
    --baseline b1 \
    --output "$OUTPUT_DIR/b1.json" \
    --ops "$OPS" --warmup "$WARMUP" --repeats "$REPEATS" --rate "$RATE_B1" --seed "$SEED" \
    > "$OUTPUT_DIR/b1.log" 2>&1

cargo bench --bench matcher -- \
    --baseline b2 \
    --output "$OUTPUT_DIR/b2.json" \
    --ops "$OPS" --warmup "$WARMUP" --repeats "$REPEATS" --rate "$RATE_B2" --seed "$SEED" \
    > "$OUTPUT_DIR/b2.log" 2>&1

cargo bench --bench cluster -- \
    --baseline b3 \
    --output "$OUTPUT_DIR/b3.json" \
    --ops "$OPS" --warmup "$WARMUP" --repeats "$REPEATS" --rate "$RATE_B3" --seed "$SEED" \
    > "$OUTPUT_DIR/b3.log" 2>&1

cargo bench --bench cluster -- \
    --baseline b4 \
    --output "$OUTPUT_DIR/b4.json" \
    --ops "$OPS" --warmup "$WARMUP" --repeats "$REPEATS" --rate "$RATE_B4" --seed "$SEED" \
    > "$OUTPUT_DIR/b4.log" 2>&1

python3 - "$OUTPUT_DIR" <<'PYEOF'
import hashlib
import json
import os
import sys

out_dir = sys.argv[1]
required = ["b1.json", "b2.json", "b3.json", "b4.json"]
reports = {}
for name in required:
    p = os.path.join(out_dir, name)
    if not os.path.isfile(p) or os.path.getsize(p) == 0:
        raise SystemExit(f"ERROR: missing or empty baseline output {p}")
    with open(p, "r", encoding="utf-8") as f:
        reports[name] = json.load(f)

base_wl = reports["b1.json"]["workload"]
base_digest = reports["b1.json"]["repeats"][0]["final_state_digest"]
for name, rep in reports.items():
    wl = rep["workload"]
    for k in ("seed", "warmup_ops", "measured_ops", "account_count", "initial_cash_per_account", "initial_position_per_account", "genesis_sha256", "workload_sha256"):
        if wl[k] != base_wl[k]:
            raise SystemExit(f"ERROR: workload mismatch in {name} key {k}: {wl[k]} != {base_wl[k]}")
    for r in rep["repeats"]:
        if r["final_state_digest"] != base_digest:
            raise SystemExit(f"ERROR: final_state_digest mismatch in {name} repeat {r['repeat_index']}")

if reports["b1.json"]["sync_enabled"] or reports["b1.json"]["consensus_enabled"]:
    raise SystemExit("ERROR: B1 must disable sync and consensus")
if not reports["b2.json"]["sync_enabled"] or reports["b2.json"]["consensus_enabled"]:
    raise SystemExit("ERROR: B2 must enable sync and disable consensus")
if reports["b3.json"]["sync_enabled"] or not reports["b3.json"]["consensus_enabled"]:
    raise SystemExit("ERROR: B3 must disable sync and enable consensus")
if not reports["b4.json"]["sync_enabled"] or not reports["b4.json"]["consensus_enabled"]:
    raise SystemExit("ERROR: B4 must enable sync and consensus")

def sha256_file(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        while True:
            chunk = f.read(65536)
            if not chunk:
                break
            h.update(chunk)
    return h.hexdigest()

artifacts = []
for fn in sorted(os.listdir(out_dir)):
    if fn == "benchmark_summary.json":
        continue
    full = os.path.join(out_dir, fn)
    if os.path.isfile(full):
        artifacts.append({
            "path": full,
            "sha256": sha256_file(full),
            "kind": "json-report" if fn.endswith(".json") else "log",
        })

summary = {
    "schema_version": "2.0.0",
    "verdict": "PASS",
    "shared_workload_sha256": base_wl["workload_sha256"],
    "shared_genesis_sha256": base_wl["genesis_sha256"],
    "shared_final_state_digest": base_digest,
    "baselines": {
        name.replace(".json", "").upper(): {
            "mode_verified": rep["mode_verified"],
            "sync_enabled": rep["sync_enabled"],
            "consensus_enabled": rep["consensus_enabled"],
            "durability_class": rep["provenance"]["durability_class"],
            "g3_eligible": rep["provenance"]["g3_eligible"],
            "flush_policy": rep["provenance"]["flush_policy"],
            "throughput_median_ops_per_sec": rep["throughput_ci95"]["median"],
            "intended_p99_ns_median": rep["intended_p99_ns_ci95"]["median"],
            "repeat_count": rep["repeat_count"],
        }
        for name, rep in reports.items()
    },
    "provenance": reports["b4.json"]["provenance"],
    "artifacts": artifacts,
}

with open(os.path.join(out_dir, "benchmark_summary.json"), "w", encoding="utf-8") as f:
    json.dump(summary, f, indent=2)
    f.write("\n")
PYEOF

echo "Benchmarks B1-B4 PASSED (output=$OUTPUT_DIR)"
