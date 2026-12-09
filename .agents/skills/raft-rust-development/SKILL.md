---
name: raft-rust-development
description: Implement focused Rust changes for Raft consensus, deterministic order matching, storage, and simulation with clean source, thorough tests, and minimal design. Use only for approved implementation tasks.
metadata:
  project: raft-replicated-order-matching-and-execution-sandbox
  role: implementation
---

# Raft Rust Development

Implement the smallest complete Rust change described by the task and plan.

Operate within the **implementer lane**. Adhere strictly to the architectural boundaries and conventions established in `AGENTS.md`.

---

## Architectural Boundaries

### 1. Pure Core Modules (`src/raft/` and `src/execution/`)
- **Deterministic State Machines:** Pure event-driven state transitions. Given the same sequence of committed entries and the same initial state, every replica must compute the exact same state and outputs.
- **Zero I/O Isolation:** Never import `tokio`, async primitives, network sockets, file system APIs, or system wall-clock functions (`Utc::now()`, `SystemTime`) inside `src/raft/` or `src/execution/`.
- **Seeded Randomness:** Any randomized logic (such as election timer jitter) must consume an explicitly passed `&mut impl RngCore` or `rng_seed: u64`.
- **Integer-Only Pricing and Quantities:** Never use `f32` or `f64` in order matching or portfolio state. Prices and cash are 64-bit integer ticks ($10^{-4}$ USD, 1 tick = $0.0001); quantities are integer lots (1 share = 1 lot).
- **Session Deduplication:** Deduplicate client requests via `(client_id, request_sequence)` stored in the replicated session table.

### 2. I/O Adapters & Market Ingestion (`src/market/`, `runtime/`, outer drivers)
- **Asynchronous Execution:** Tokio runtime, Reqwest HTTP client, rate limiting, and network channels reside exclusively here.
- **Atomic File Writes:** Use write-to-temp and atomic rename patterns (`.tmp`, `.checkpoint`) to prevent corrupted states on crash or interruption.
- **Storage Layout:** Hive-partitioned Parquet files (`symbol=<SYMBOL>/date=<YYYY-MM-DD>/<type>.parquet`) using Arrow schemas.

---

## Code Quality & Conventions

1. **Error Handling:**
   - Use domain-specific error enums with `thiserror` (see `src/market/error.rs`).
   - Return typed `Result<T, CustomError>` instead of `unwrap()` or `expect()`.
2. **Docstrings:**
   - `src/lib.rs` specifies `#![warn(missing_docs)]`. Provide clear docstrings for all public types, traits, and functions.
3. **Tests:**
   - Add targeted unit and integration tests for all new behaviors.
   - Test both normal cases and boundary/failure cases (e.g., log conflict repair, duplicate client requests, insufficient cash/position).
   - Prefer deterministic, fast unit tests without external network or socket dependencies.
4. **Gates:**
   - Always run the full verification checklist before finishing:
     ```bash
     export PATH="$HOME/.cargo/bin:$PATH"
     cargo fmt --check
     cargo check
     cargo clippy --all-targets
     cargo test <targeted_module>
     ```
