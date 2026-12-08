# m06-t02 Code Review Evidence

- **Task:** `m06-t02` — Expose node/replay/inspect CLI and SMA driver
- **Reviewer:** `raft-reviewer`
- **Verdict:** **READY**

## Review Summary
- **Client & Replay (`src/client/mod.rs`, `src/replay/driver.rs`, `src/replay/mod.rs`):**
  - `RetryingClient::prepare_encoded_request` and `pending_bytes` preserve exact original canonical `Request` bytes across `NotLeader`, `Retryable`, and `Timeout` retries without mutating `(client_id, request_sequence)`.
  - `LockstepReplayDriver` maintains two distinct client identities (`publisher` and `strategy_client`), initializes `Genesis`, performs apply-stage waits, handles final-bar `NoNextBar` cleanly, and submits normalized trace payloads rather than per-replica market input.
- **CLI, Config & SMA (`src/args.rs`, `src/cli.rs`, `src/common/config.rs`, `src/strategy/sma_crossover.rs`, `config/market.toml`, `config/strategy.toml`):**
  - Existing `list`, `bars`, `trades`, `quotes`, and `plot` subcommands are preserved alongside new `node`, `replay`, and `inspect` subcommands (`D-16`).
  - `SmaCrossover` uses integer-only checked arithmetic (`long_window * sum_short > short_window * sum_long`), enforces 20-bar warmup and no-lookahead via `StrategyCallback::on_bar_close`, prevents short selling, and fails closed on overflow.
- **Non-Blocking Observations:**
  - Pre-existing `clippy` warnings remain in `src/market/download/checkpoint.rs` and `src/plots/*` (`28` total); `0` warnings exist in `m06-t02` deliverables.
