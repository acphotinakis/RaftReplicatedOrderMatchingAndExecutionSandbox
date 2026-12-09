# Distributed Systems Technical Prose Style Guidelines

Adopt the style of peer-reviewed distributed systems research (e.g., USENIX ATC, OSDI, SOSP, EuroSys).

## Plain English & Reader Independence (Mandatory)

1. **ONLY Plain English — Zero Internal Milestone or Task Codes**:
   - Never write internal milestone or task IDs (`m07-t01`, `m07-t02`, `m05-t03`, `m06-t03`, `m04-t03`) or opaque internal scenario/baseline/invariant codes (`F01`–`F17`, `B1`–`B4`, `R1`–`R7`, `G1`–`G5`, `LIVE-01`) in report prose or tables.
   - Always describe guarantees, fault-injection scenarios, and performance baselines by their plain-English names (e.g., "consensus safety", "leader crash during replication", "execution-only baseline", "durable 3-node Raft quorum baseline").
2. **Write as if the Reader Has No Direct Access to the Codebase**:
   - Treat the report as a completely self-contained technical document.
   - Do not point the reader to internal repository paths (`src/raft/`, `docs/specs/raft-design.md`, `docs/milestones/...`) to explain how something works. Explain the architecture, data structures, algorithms, and experimental setup directly in the report.
   - In the **Manual** section (`05_manual.tex`), provide concrete, self-contained build and CLI commands rather than telling the reader to "see the repo".

## Precision & Scientific Integrity

1. **Retain Systems Terminology**:
   - Use exact, standard distributed-systems terms: Replicated State Machine (RSM), Central Limit Order Book (CLOB), Write-Ahead Log (WAL), `F_FULLFSYNC` / `fdatasync`, quorum replication, leader election, log matching, canonical state digest ($\Delta D = 0$), idempotency key `(client_id, request_sequence)`.
   - Distinguish the pure deterministic core (consensus logic and order matching) from effectful I/O adapters (network transport and disk persistence).
   - Keep integer tick/lot units exact ($10^{-4}$ USD per tick, 1 share per lot).
2. **Guarantee & Platform Precision**:
   - State safety, deterministic state parity, crash durability, idempotency, and liveness explicitly in plain English.
   - Always qualify crash durability on macOS (`Darwin 25.6.0`): protocol and recovery tests pass with `F_FULLFSYNC`, but physical media durability is not claimed on macOS (`non-durable`); full physical crash-durability certification requires Linux `fdatasync` with verified write-cache flushing.
   - Never claim "exactly-once network delivery" (use **effectively-once logical execution**), HFT/kernel-bypass latency, or completed snapshot recovery (log compaction/snapshotting is deferred).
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
