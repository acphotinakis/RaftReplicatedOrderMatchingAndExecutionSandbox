---
name: raft-rust-router
description: Route Raft replicated order matching and execution sandbox planning, implementation, review, and verification tasks to the smallest relevant set of skills. Use when planning, implementing, debugging, or reviewing codebase work.
metadata:
  project: raft-replicated-order-matching-and-execution-sandbox
  role: router
---

# Raft Replicated Sandbox Skill Router

Follow `AGENTS.md` and the active agent's permission boundaries. Load the smallest relevant set of skills needed for the task. A route is a recommendation, not an authorization: never bypass access restrictions or modify files outside the agent's declared edit envelope.

## Architectural Boundaries

- **Consensus Core (`src/raft/`):** Pure deterministic Raft state machine (`RaftCore`). Leader election, heartbeats, `RequestVote`, `AppendEntries`, majority commit, log conflict repair, and ordered apply. **No Tokio, sockets, filesystem, or wall-clock I/O permitted.** Seeded PRNG (`rng_seed: u64`) only.
- **Order Matching & Accounting (`src/execution/`):** Pure deterministic CLOB matching engine with price-time priority. Integer-only ticks ($10^{-4}$ USD) and integer share lots. Portfolio cash/position reservations, replicated deduplication `(client_id, request_sequence)`, and SHA-256 canonical state digests ($\Delta D = 0$). **No floating-point arithmetic permitted.**
- **Market Ingestion & Storage (`src/market/`):** Historical Alpaca HTTP ingestion, token-bucket rate limiter, daily sliding windows, and Hive-partitioned Parquet/Arrow storage (`data/parquet/`).
- **Visualization (`src/plots/`):** Plotters-based chart generation for market bars, quotes/spread, trades, and order tape walks.
- **I/O & Persistence Drivers (`runtime/`, outer runtime drivers):** Tokio asynchronous runtime, gRPC/RPC transport, disk WAL persistence with checksums, and crash-recovery drivers.
- **Simulation & Verification (`tests/`, `experiments/`):** Discrete-event simulated network (delay, drop, partition, reorder), property-based testing (`proptest`), Loom concurrency checks, and Criterion/HdrHistogram performance benchmarks.

## Routing Table

| Work Focus | Recommended Skills |
| :--- | :--- |
| **Milestone & Architecture Planning** | `raft-research-planning`, `raft-implementation-planner` |
| **Code Inspection & Discovery** | `rust-symbol-analyzer`, `rust-code-navigator`, `rust-call-graph`, `rust-trait-explorer` |
| **Dependency Analysis & Architecture** | `rust-deps-visualizer` |
| **Rust Language Mechanics** | `m01-ownership`, `m02-resource`, `m03-mutability`, `m04-zero-cost`, `m06-error-handling` |
| **Code Style & Clippy Lints** | `coding-guidelines` |
| **Performance, Profiling, Benchmarks** | `m10-performance` |
| **Refactoring & Code Modernization** | `rust-refactor-helper` |
| **Unsafe Code, Low-Level Concurrency, WAL** | `unsafe-checker` |
| **Testing, Simulation, Quality Gates** | `test-master` |
| **Code Review & Diagnostic Audits** | `code-reviewer` |
| **CI / Build Automation** | `devops-engineer` |
| **Git Commits & Staging** | `git-commit` |

Planning agents produce specifications and task maps without modifying product code. Only implementers write source code and tests. Reviewers and verifiers operate read-only or record execution reports without modifying source.
