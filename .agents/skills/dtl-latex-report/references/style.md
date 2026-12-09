# Distributed Systems Technical Prose Style Guidelines

Adopt the style of peer-reviewed distributed systems research (e.g., USENIX ATC, OSDI, SOSP, EuroSys).

## Precision & Scientific Integrity

1. **Retain Systems Terminology**:
   - Use exact project terms: Replicated State Machine (RSM), Central Limit Order Book (CLOB), Write-Ahead Log (WAL), `F_FULLFSYNC` / `fdatasync`, quorum replication, leader election, term/index invariants (`R1`–`R7`), canonical state digest ($\Delta D = 0$), idempotency key `(client_id, request_sequence)`.
   - Distinguish pure deterministic core (`src/raft/`, `src/execution/`) from effectful I/O adapters (Tokio, TCP, WAL persistence).
   - Keep integer tick/lot units exact ($10^{-4}$ USD per tick, 1 share per lot).
2. **Guarantee & Platform Precision**:
   - State `G1`–`G5` explicitly and accurately.
   - Always qualify `G3` (Crash Durability) on macOS (`Darwin 25.6.0`): protocol and recovery tests pass with `F_FULLFSYNC`, but `durability_class` is `non-durable` (`g3_eligible: false`).
   - Never claim "exactly-once network delivery" (use **effectively-once logical execution**), HFT/kernel-bypass latency, or completed snapshot recovery (`F17` is deferred).
3. **Concise Two-Column Prose**:
   - Keep abstract self-contained and understandable to a computer science reader without internal jargon left undefined.
   - Use inline numbered lists `(1) ...; (2) ...; (3) ...` or compact `enumitem` lists to avoid wasted vertical whitespace in two-column layout.
   - Avoid filler, meta-announcements ("In this section we will..."), and speculative future claims not backed by `docs/specs/limitations.md`.

## Writing Mechanics

1. Use clear, direct technical English.
2. Keep sentences concise (typically 15–30 words); avoid both choppy fragments and multi-line run-on sentences.
3. Verify subject-verb agreement, articles (`a`/`an`/`the`), and `its` vs. `it's`.
4. Do not overuse adjectives or adverbs; let measured numbers (`5,050.13 ops/s`, `158.3 µs`, `36.50 ops/s`, `1.74 s`) carry the argument.
5. Proofread each paragraph in context so claims flow logically from motivation -> architecture -> empirical evidence -> limitations.
