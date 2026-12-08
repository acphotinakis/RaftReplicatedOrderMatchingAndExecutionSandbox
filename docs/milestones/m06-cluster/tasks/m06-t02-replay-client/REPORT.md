# m06-t02 Execution Report: Node/Replay/Inspect CLI and SMA Driver

- **Task:** `m06-t02` — Expose node/replay/inspect CLI and SMA driver
- **Base revision:** `b2514f5` (plus `m06-t01` and `m06-t02` working-tree deliverables)
- **Predecessor check:** `m06-t01` confirmed accepted (`docs/milestones/m06-cluster/tasks/m06-t01-runtime/REPORT.md`, reviewer `READY`, verifier `PASS`).

## Summary of Changes Implemented

1. **`config/market.toml`, `config/strategy.toml`, & `src/common/config.rs` & `src/common/mod.rs`**:
   - Populated `config/market.toml` (instrument `SPY`, `price_scale_exp = -4`, `market_publisher_id = 1`, `external_account_id = 99`, bar parameters, and initial accounts) and `config/strategy.toml` (`short_window = 5`, `long_window = 20`, `order_qty_lots = 10`, `strategy_client_id = 2`, `allow_short = false`).
   - Added `MarketConfig`, `MarketAccountConfig`, and `StrategyConfig` TOML parsing and validation in `src/common/config.rs` with `to_genesis()` and `bar_parameters()` helpers.
2. **`src/strategy/sma_crossover.rs` & `src/strategy/mod.rs`**:
   - Implemented `SmaCrossover` with integer-only checked arithmetic (`long_window * sum_short > short_window * sum_long`), explicit 20-bar warmup, no lookahead (`StrategyCallback::on_bar_close`), no short selling, and fail-closed overflow handling (`StrategyError::ArithmeticOverflow` / `overflowed()`).
3. **`src/client/mod.rs`, `src/replay/driver.rs`, & `src/replay/mod.rs`**:
   - Added `RetryingClient::prepare_encoded_request` and `pending_bytes` in `src/client/mod.rs` to submit pre-encoded canonical `Request` bytes and preserve exact original bytes across retries.
   - Implemented `ClusterSubmitter`, `NodeRuntimeSubmitter`, and `LockstepReplayDriver` in `src/replay/driver.rs` (distinct from `m01`'s pure `src/market/replay.rs`), enforcing two distinct client identities (`publisher` and `strategy_client`), `Genesis` initialization, apply-stage waits, `NoNextBar` final-bar handling, and identical bytes on retry.
4. **`src/args.rs`, `src/cli.rs`, & `src/lib.rs`**:
   - Preserved all existing `list`, `bars`, `trades`, `quotes`, and `plot` subcommands (`D-16`) and added `node`, `replay`, and `inspect` subcommands.
   - Exported `pub mod replay;` and `pub mod strategy;` in `src/lib.rs`.
5. **`tests/replay_cli.rs`**:
   - Added 5 integration tests covering 5/20 SMA warmup & no-lookahead & no-short-selling, integer SMA overflow fail-closed behavior, lockstep replay with two client identities & final `NoNextBar`, stable retry keys & identical canonical bytes across `NotLeader`/`Retryable`/`Timeout` + `VerifiedTrace` replay, and TOML/CLI regression checks for all existing and new subcommands.

## Validation Commands & Observed Output

- `cargo fmt --check`: PASS (exit 0)
- `cargo check`: PASS (exit 0)
- `cargo clippy --all-targets`: PASS (exit 0); 28 pre-existing warnings in `market`/`plots`, 0 warnings in `m06-t02` files.
- `cargo test --test replay_cli -- --list`: PASS (`5 tests, 0 benchmarks`).
- `cargo test --test replay_cli`: PASS (`5 passed; 0 failed; 0 ignored`).
- `cargo test --lib market::`: PASS (`20 passed; 0 failed; 0 ignored; 10 filtered out`).
- `cargo test --test market_download`: PASS (`1 passed; 0 failed; 0 ignored`).
- `cargo run -- list`: PASS (`Market data commands: bars, quotes, trades`).

## Deviations from Plan

- None.
