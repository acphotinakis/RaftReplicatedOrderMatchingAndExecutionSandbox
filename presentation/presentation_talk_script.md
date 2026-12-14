# Presentation Talking Script (8–10 Minutes)

**Deck:** `presentation_slides.pptx` (6 slides)  
**Target Duration:** ~9 minutes (~1,220 words at ~135 words/min)

---

## Slide 1 — Title Slide (`0:00 – 0:30` | 30 sec)

Good afternoon, everyone. I'm Andrew Photinakis, and today I'm presenting my CSCI 652 project: **Deterministic Order Matching and Portfolio Execution over Raft Consensus**.

At a high level, this project explores what it takes to run a financial order-matching engine and portfolio ledger on top of a replicated state machine—without losing consistency or executing orders twice when leaders crash.

---

## Slide 2 — Overview (`0:30 – 1:45` | 1 min 15 sec)

Let's start with the core question: **After a leader crash, do replicas applying the same committed log prefix produce identical fills and balances, and does a client retry return its cached outcome without executing the order twice?**

Agreeing on log order alone isn't enough for a trading system. First, there's a **duplicate-execution risk**: if a client submits a buy order, the leader commits and applies it, and then crashes before replying, a naive retry on the new leader could execute a second buy. Second, there's a **non-determinism hazard**: clock-dependent logic, floating-point differences, or inconsistent tie-breaking at a price level can cause replicas to pick different fills from the exact same log.

To test this, I built a **fixed three-node Raft cluster** in Rust with TCP transport and a CRC32C write-ahead log, coupled to a deterministic central limit order book and integer portfolio ledger. I drove it with a 5/20 simple moving average replay client over historical SPY market data, and evaluated it with a **bounded TLA+ model check**, **16 fault-injection scenarios**, **10 historical replays**, and **controlled latency benchmarks**. Across the 10,000-bar replays, replicas agreed across **20,668 common applied indexes** with zero digest mismatches.

---

## Slide 3 — Methodology (1/2): Architecture, Raft & WAL (`1:45 – 3:45` | 2 min)

Moving to methodology—the most important architectural boundary in this system is **strict core isolation**. Look at the pipeline at the top: the **Replay Client** talks to a **Tokio Node Driver**, which handles TCP networking, 50-millisecond ticks, and disk storage. Below that sit the **Pure Raft Core** and the **Pure Execution** engine, feeding **SHA-256 evidence digests** at every applied index.

The isolation invariant is that the consensus and matching cores perform **zero** async, network, disk, or wall-clock I/O. Every market quote, trade, and client order enters exclusively through the committed Raft log. Because the cores are pure functions of their inputs, a seeded deterministic simulator can drive the exact same state machines as the live TCP cluster.

On the **consensus** side, each of the three nodes uses a seeded PRNG election timer of 10 to 20 logical ticks—500 to 1,000 milliseconds—and tracks distinct votes per term. Log replication uses unpipelined TCP append requests capped at 64 entries per RPC, with request correlation checks and backtracking via the follower's last log index. Leaders commit via a majority-replicated entry in their current term, establish a no-op barrier right after election, and enforce strict **persist-then-send** ordering.

On the **durability** side, hard state—term and vote—is updated atomically by writing to a temporary file, syncing, renaming over the active file, and syncing the parent directory. Log entries live in a length-framed **CRC32C write-ahead log**. On restart, recovery truncates an incomplete trailing record from a crash, refuses startup on mid-log corruption, and replays the committed prefix from scratch to rebuild the order book.

---

## Slide 4 — Methodology (2/2): Execution & Retries (`3:45 – 5:45` | 2 min)

Next is how we guarantee **identical execution** and **effectively-once retries**.

In the **deterministic order book**, bids rank high-to-low and asks low-to-high, with ties broken deterministically by `(committed_log_index, ordinal)`. All prices and cash use **64-bit integer ticks** of one ten-thousandth of a dollar (`$0.0001`), and quantities use integer share lots—no floating-point math and no host clocks anywhere. Application runs in two phases: checked arithmetic validates the transition first, and only then commits infallible state mutations.

Now trace the **failover retry flow** at the top of the slide:
1. A client submits an order tagged with `(client_id, sequence, payload)`.
2. The original leader commits it, applies it, and caches the outcome in a **replicated session table**.
3. Suppose the leader **crashes before replying**.
4. A new leader is elected and applies the committed prefix—so it already has that session entry.
5. The client times out and retries the **exact same ID, sequence, and payload**.
6. The session table matches the sequence and canonical payload digest and **returns the cached outcome** without executing a second fill.

Notice why the payload matters: if a client reuses a sequence number with a *different* payload, or sends a stale sequence or a gap, the sequence gate rejects it before mutating state. Meanwhile, the effect coordinator ensures an applied reply is only returned after the storage token and application outcome both complete while leadership is still valid. And after each applied entry, nodes log SHA-256 digests of the log, full state, and individual components so an offline checker can verify agreement at every common index.

---

## Slide 5 — Results: Correctness, TLC & Benchmarks (`5:45 – 7:45` | 2 min)

Here are our experimental results.

On the top-left table, **all 16 fault-campaign scenarios passed**: 3 core protocol tests, 2 simulation tests including quorum loss, 3 WAL crash-recovery tests, and 8 multi-process TCP failover tests covering crashes before append, after local sync, after majority replication, and after apply.

Separately, **TLC 2.19** ran a bounded TLA+ model check—3 nodes, up to 2 terms, 2 log entries, and crash bound 1—exploring **129,334,539 distinct states** to depth 69 with **zero invariant errors**. And across **10 historical replays** from 250 to 10,000 bars in both memory-only and synced modes, offline digest checks found zero mismatches—checking **20,668 common applied indexes** in each 10,000-bar run.

Below that are our **controlled benchmark medians** over 5 repeats on an Apple M5 Pro. Looking at Figure 1 and the table:
- **Execution only** hit **5,050.14 ops/s** at 5,000 offered (`1.46 µs` intended p99).
- **Execution + synced WAL** hit **200.80 ops/s** at 200 offered (`4.02 ms` intended p99).
- **Memory-only Raft** hit **504.76 ops/s** at 500 offered (`223.54 µs` intended p99).
- **Raft + synced WAL**—at 100 offered ops/s—achieved **33.21 ops/s**.

Notice the gap on that last row: service p99 from actual issue was **39.02 ms**, but **intended p99** from scheduled arrival reached **2.00 seconds** because the cluster couldn't keep up with 100 ops/s and requests queued before issue. Similarly, in Figure 2, 10,000-bar lockstep replay took **760 seconds** in memory-only mode versus **1,326 seconds** with synchronized storage.

---

## Slide 6 — Final Comments (`7:45 – 9:00` | 1 min 15 sec)

To wrap up:

**Summary of results:** All 16 campaign scenarios passed, all 10 historical replays had zero digest mismatches with 20,668 common applied indexes in each 10k-bar run, and the bounded TLC check found zero invariant errors across 129.3 million states. In benchmarks, memory-only Raft sustained 504.76 ops/s at 500 offered, while synchronized Raft sustained 33.21 ops/s at 100 offered.

**Challenges faced:** First, at 100 offered ops/s, synchronized Raft fell behind—creating that 2.00-second intended p99 versus 39.02-millisecond service p99, which shows why evaluations have to measure queueing delay alongside service time. Second, preventing duplicate fills on crash-before-reply required canonical payload digests in the replicated session table. Third, keeping all I/O, wall-clocks, and floats out of the consensus and execution cores—while letting the driver supply logical ticks—took strict boundary discipline.

**Completion status:** The fixed 3-node cluster, CRC32C WAL, deterministic CLOB, integer ledger, 5/20 SMA replay, digest checker, and bounded TLA+ check are complete. Limitations are single-instrument loopback TCP, fail-stop CRC32C without mid-log repair, and macOS `F_FULLFSYNC` being classified non-durable for physical media. Future work includes log compaction and snapshots, dynamic membership, a Linux `fdatasync` media-durability run, and a matched-rate load sweep.

Thank you—I'm happy to take any questions.

---

## Pacing Summary

| Slide | Topic | Target Time |
| :--- | :--- | :--- |
| **1** | Title | `0:00 – 0:30` (`0:30`) |
| **2** | Overview & Problem | `0:30 – 1:45` (`1:15`) |
| **3** | Methodology 1/2 (Architecture, Raft, WAL) | `1:45 – 3:45` (`2:00`) |
| **4** | Methodology 2/2 (CLOB, Retries, Digests) | `3:45 – 5:45` (`2:00`) |
| **5** | Results (Campaign, TLC, Benchmarks) | `5:45 – 7:45` (`2:00`) |
| **6** | Final Comments (Summary, Challenges, Status) | `7:45 – 9:00` (`1:15`) |
