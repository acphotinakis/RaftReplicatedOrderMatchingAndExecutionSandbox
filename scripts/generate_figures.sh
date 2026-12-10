#!/usr/bin/env bash
set -euo pipefail

export PATH="/opt/homebrew/bin:$HOME/.cargo/bin:$PATH"

BENCH_DIR="${1:-results/baseline_2026-12-09/benchmarks}"
REPLAY_DIR="${2:-results/replay}"
FIG_DIR="${3:-results/figures}"
REPORT_FIG_DIR="report/figures"

mkdir -p "$FIG_DIR" "$REPORT_FIG_DIR"

echo "=== [1/3] Generating benchmark & replay charts ==="
cargo run --quiet --bin generate-figures -- \
    --benchmarks "$BENCH_DIR" \
    --replay "$REPLAY_DIR" \
    --out "$FIG_DIR"

echo "=== [2/3] Generating market data charts ==="
cargo run --quiet --bin raft_replicated_order_matching_and_execution_sandbox -- plot \
    --symbol SPY \
    --data-type bars \
    --input-file data/raw/bars/SPY_bars.parquet \
    --output-file "$FIG_DIR/spy_bars.png"
if [[ -f "data/raw/bars/SPY_close_volume.png" ]]; then
    cp "data/raw/bars/SPY_close_volume.png" "$FIG_DIR/spy_bars.png"
fi

cargo run --quiet --bin raft_replicated_order_matching_and_execution_sandbox -- plot \
    --symbol SPY \
    --data-type quotes \
    --input-file data/parquet/quotes/symbol=SPY/date=2024-01-03/quotes.parquet \
    --start-time 09:30:00 \
    --end-time 10:00:00 \
    --output-file "$FIG_DIR/spy_quotes_nbbo.png"

cargo run --quiet --bin raft_replicated_order_matching_and_execution_sandbox -- plot \
    --symbol SPY \
    --data-type trades \
    --input-file data/parquet/trades/symbol=SPY/date=2024-01-03/trades.parquet \
    --start-time 09:30:00 \
    --end-time 10:00:00 \
    --output-file "$FIG_DIR/spy_trades_profile.png"

cargo run --quiet --bin raft_replicated_order_matching_and_execution_sandbox -- plot \
    --symbol SPY \
    --data-type tape-walk \
    --input-file data/parquet/quotes/symbol=SPY/date=2024-01-03/quotes.parquet \
    --secondary-file data/parquet/trades/symbol=SPY/date=2024-01-03/trades.parquet \
    --start-time 09:30:00 \
    --end-time 09:35:00 \
    --output-file "$FIG_DIR/spy_tape_walk.png"

echo "=== [3/3] Syncing figures to $REPORT_FIG_DIR ==="
cp "$FIG_DIR"/*.png "$REPORT_FIG_DIR/"

ls -lh "$FIG_DIR" "$REPORT_FIG_DIR"
