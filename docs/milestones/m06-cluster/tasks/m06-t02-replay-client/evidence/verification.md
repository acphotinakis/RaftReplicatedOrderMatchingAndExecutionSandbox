# m06-t02 Independent Verification Evidence

- **Task:** `m06-t02` — Expose node/replay/inspect CLI and SMA driver
- **Verifier:** `raft-verifier`
- **Git HEAD:** `e061b24e7a0c45aa878197c01befd825be183cca` (with `m06-t02` working-tree deliverables)
- **Verdict:** **PASS**

## Verification Commands & Observed Outputs

### 1. Formatting, Type-Checking, and Linting
- `cargo fmt --check`
  - **Exit code:** `0`
  - **Observed output:** clean (no formatting diffs)
- `cargo check`
  - **Exit code:** `0`
  - **Observed output:** `Finished dev profile [unoptimized + debuginfo] target(s) in 0.11s`
- `cargo clippy --all-targets`
  - **Exit code:** `0`
  - **Observed output:** `28` pre-existing warnings in `src/market/download/checkpoint.rs` (1) and `src/plots/plot_{bars,quotes,tape,trades}.rs` (27); `0` warnings in `m06-t02` deliverables (`src/replay/*`, `src/strategy/*`, `src/client/mod.rs`, `src/common/config.rs`, `src/args.rs`, `src/cli.rs`, `src/lib.rs`, `tests/replay_cli.rs`).

### 2. `replay_cli` Test Listing & Execution
- `cargo test --test replay_cli -- --list`
  - **Exit code:** `0`
  - **Observed output:** `5 tests, 0 benchmarks` (>= 3 required):
    - `lockstep_replay_final_no_next_bar_and_two_client_identities: test`
    - `lockstep_replay_stable_retry_keys_and_identical_bytes: test`
    - `market_strategy_toml_configs_and_cli_regression_fixtures: test`
    - `sma_crossover_integer_overflow_fails_closed: test`
    - `sma_crossover_warmup_no_lookahead_and_no_short_selling: test`
- `cargo test --test replay_cli`
  - **Exit code:** `0`
  - **Observed output:** `test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s`

### 3. Regression & Ingestion Checks
- `cargo test --test runtime_transport`
  - **Exit code:** `0`
  - **Observed output:** `test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.40s`
- `cargo test --lib market::`
  - **Exit code:** `0`
  - **Observed output:** `test result: ok. 20 passed; 0 failed; 0 ignored; 10 filtered out; finished in 0.05s`
- `cargo test --test market_download`
  - **Exit code:** `0`
  - **Observed output:** `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s`
- `cargo run -- list`
  - **Exit code:** `0`
  - **Observed output:** `Market data commands: bars, quotes, trades`

### 4. Pure-Core Isolation Check
- `grep -rnE "tokio|std::net|std::fs|Utc::now|SystemTime|TcpStream|TcpListener|File::open" src/raft/ src/execution/`
  - **Exit code:** `1` (0 matches)
  - **Observed output:** Zero forbidden I/O, async runtime, socket, filesystem, or wall-clock references in `src/raft/` or `src/execution/`.

## Conclusion
All required `m06-t02` gates, behavioral tests, regression checks, and pure-core isolation invariants passed without source or test modifications.
