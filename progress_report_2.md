# Project Progress Report: Replicated Order Matching with Raft

**Prepared for:** Professor Kumar  
**Course:** CSCI 652 — Distributed Systems  
**Date:** November 30, 2026  
**Implementation history reviewed through:** November 27, 2026

## Project at a glance

This project studies whether three computers running the Raft consensus algorithm can maintain identical copies of a simplified trading system when a leader fails, messages are delayed or lost, and failed nodes recover. The trading system accepts historical market events and orders, matches eligible orders, and tracks account balances and positions. The central question is whether the replicas can agree both on **the sequence of events** and on **the resulting financial state**.

The project has implemented the core trading logic, the core Raft algorithm, and a repeatable simulator that connects them. Selected simulated failure tests pass. The next major steps are to finish checking a formal model, implement disk-backed recovery, run the system as three actual node processes, and conduct the final experiments. **The project has not yet demonstrated durable recovery or real-process failover.**

## Why this problem matters

A trading system changes state whenever an order is accepted or matched. If a leader crashes immediately after executing an order, a client may not know whether the order succeeded and may retry it. A replacement leader must not lose a previously confirmed order or execute the same logical order twice. At the same time, every replica needs to reach the same balances, positions, and outstanding orders.

Raft addresses agreement on an ordered log of commands. It does not, by itself, guarantee that application code will produce identical results on every node or that disks truly preserve acknowledged data. This project combines consensus with a deliberately deterministic application and tests these separate pieces together. The goal is to evaluate the guarantees under stated assumptions, not claim that Raft eliminates every possible failure.

## How the proposed system works

The system has three designated nodes. One acts as leader and receives commands; it sends proposed log entries to the other two. An entry can be committed when the Raft rules are satisfied and a majority has replicated it. With three nodes, a majority is two. Once committed, entries are applied in order to each node's copy of the trading state. If the leader fails, the remaining two nodes can elect a replacement. If two nodes are unavailable, the cluster cannot form a majority and must stop making progress until one returns.

The intended path for a historical market event or client order is:

1. Prepare the market event or order in a consistent, exact representation.
2. Submit it to the current leader and replicate it through the Raft log.
3. Apply it to the matching engine and portfolio only after it is committed.
4. Compare compact summaries, called **digests**, of the replicas' logs and state at the same applied log position. Matching digests provide a practical check for divergence.

Prices and cash use integer units of $0.0001; quantities use whole-share units. This avoids floating-point rounding differences in the core financial calculations. Each client request also has a client identifier and sequence number. If a response is lost, the client can retry the same request, and the replicated session records can return the original outcome instead of executing it again. This is an **effectively-once logical execution** goal, subject to the client reusing the same identifier, sequence number, and request contents.

The cluster has **fixed membership**: its three node identities do not change during an experiment. Restarting a node with its preserved state is within the intended failure model; automatically replacing it with a blank node or changing cluster membership is not. Three nodes are sufficient to study majority agreement and recovery from one unavailable node, but do not represent the performance or membership-management behavior of larger clusters.

## Research objectives

The planned experiments evaluate five related properties:

- **Log agreement:** Nodes do not disagree about committed commands at the same log position.
- **Deterministic application:** Nodes applying the same committed sequence produce the same orders, balances, and positions.
- **Durability:** A successfully acknowledged request remains recoverable after failures, within the assumed storage failure model.
- **Retry safety:** A repeated logical request does not create an additional trade or other duplicate effect.
- **Conditional progress:** The system can resume committing work when a majority can communicate and the network is sufficiently stable. It does not promise progress without a majority.

A further objective is to measure the performance cost of consensus and durable storage. These are questions to investigate; the current results do not establish all five properties for the complete deployed system.

## Progress by milestone

### 1. System rules and interfaces — completed

The project defined the commands and responses used by the trading system and the boundary between the Raft algorithm and the code that performs storage, networking, and application work. The core produces requests for outside effects and waits for completion where ordering matters. This separation makes the algorithm easier to test under controlled failures and establishes the groundwork for ensuring that data is persisted before dependent responses are sent.

### 2. Historical data and repeatable inputs — completed

An earlier phase built tools to download historical market data from Alpaca, save data in CSV and partitioned Parquet files, and plot bars, quotes, and trades. Subsequent work added conversion of source records into exact integer-valued events, verified trace files, and a manifest describing the trace. A bar adapter defines when information from an OHLCV bar becomes available, helping prevent a strategy from seeing future information.

An important input limitation remains: if a price was already rounded into a binary floating-point value, the exact original decimal cannot always be reconstructed. Exact replay therefore needs preserved decimal input or must reject data whose original precision cannot be established. The bar adapter also models simplified synthetic quotes; it does not recreate the full historical order book.

### 3. Matching and account state — completed

The deterministic trading engine includes a limit-order book, matching against eligible liquidity, cash and share reservations, settlement, and portfolio accounting. It also records client sessions and prior outcomes for retry handling. Digests summarize the state and log in a consistent form, allowing comparisons across replicas.

This is a simplified market model. For example, it does not currently implement order cancellation or live brokerage execution. The purpose is to provide a concrete state machine whose correctness can be examined under consensus and failure, not to model every exchange rule.

### 4. Raft consensus core — implemented and verified at the task level

The core now includes leader elections, seeded election timing, votes and terms, replication of log entries, repair of conflicting uncommitted entries, rules for commitment, and ordered delivery to the application. It separates decision-making from real network and disk operations. Tests and task-level reviews have been recorded for these components.

This is a core algorithm implementation, not yet a complete networked, disk-backed cluster. In particular, the presence of persistence-related interfaces does not demonstrate physical durability.

### 5. Simulation and formal modeling — partially complete

A deterministic simulator connects three copies of the consensus core and application with a simulated network and memory-backed storage. A fixed random seed makes a run repeatable. An observer checks recorded protocol and application invariants and compares replica histories. The simulator also includes a client that retries requests after failures.

Recorded integration tests include agreement at matching log positions, retry after a lost response and leader failure, unreliable message delivery, and inability to commit after loss of quorum. The independent fault-test record reports **11 passing tests** covering selected crash points, partitions, stale candidates, dropped or delayed messages, repair of divergent uncommitted entries, quorum loss, and repeatability. These tests were rerun successfully for this report. They use simulated storage and therefore do not establish that disk writes survive a real crash.

A separate abstract model was written in TLA+, a language for describing system behavior, and checked with its TLC model checker. The test setup detected an intentionally false property, demonstrating that this negative check could fail as expected. The main run explored approximately **366 million generated states**, including about **42 million distinct states**, without a reported violation before it was cancelled. About six million states were still queued in the last retained progress line. **The check did not finish**, so there is no completed formal verification result. Even a completed bounded check would apply only to the stated model and bounds; it would not prove the Rust code or filesystem implementation correct.

### 6. Disk durability and recovery — planned

The next storage milestone will add a write-ahead log: an ordered on-disk record of changes that nodes can recover after a crash. It will also preserve essential Raft state, check records for corruption, and define how to handle an interrupted final write. Tests are planned around failures during writing, synchronization, truncation, and restart.

This work is necessary to evaluate whether an acknowledged request survives real process crashes. The claim will still depend on the operating system and storage device honoring the project's synchronization assumptions.

### 7. Real three-node cluster — planned

The project must then run three node processes with actual network communication, connect them to durable storage, and add a client that replays market data and drives the trading strategy. Planned tests include killing a leader, retrying a request whose response was lost, allowing an offline follower to catch up, losing quorum, and restarting nodes from disk. The team will compare replica histories and financial state after recovery.

The network transport and message format have not yet been selected. That decision is a prerequisite for implementing the networked node runtime. This milestone also depends on the simulation and durability work.

### 8. Experimental evaluation and final report — planned

The final phase will collect reproducible correctness results and compare four planned configurations: an in-memory matching engine alone; a single node with durable storage; three communicating Raft nodes with memory-only storage; and three Raft nodes with durable storage. These comparisons are intended to separate the costs of matching, disk persistence, and replication. Planned measurements include throughput and latency, including slow requests during disruption.

The final deliverables are a correctness campaign, performance results, a scientific report, and a demonstration. **No final benchmark numbers or end-to-end correctness conclusions are available yet.**

## Current blockers and risks

1. **Formal-model completion:** The model checker was stopped before exhausting its queue. The size of the explored state space is a practical resource concern. The model and its bounds need a completed run and separate review; the partial run does not indicate a discovered violation.
2. **Missing durable recovery:** The current integrated failure evidence is memory-backed. Disk persistence, interrupted writes, and restart behavior remain to be implemented and tested.
3. **Network design choice:** A transport and message format must be selected before the real-node communication layer can be completed. A bounded message format is proposed, but no final decision is recorded.
4. **Evidence coverage:** Passing chosen simulation scenarios does not cover every possible execution. Real-process experiments and storage tests are needed to complement simulation and the abstract model.
5. **Scope and realism:** The project targets Raft consensus among three fixed members; it does not support changing membership or using snapshots to compact the log. These exclusions do not prevent leader elections or agreement, but the log will grow and recovery may take longer over time. The trading model also excludes order cancellation and live brokerage. Its simplified liquidity and historical-bar assumptions limit conclusions about real trading performance.

## Immediate priorities

Complete and review the formal-model check; implement and test the durable log and recovery path; settle the network transport; then integrate and test the real cluster. After that, run the correctness and performance campaigns and report results with their assumptions and limitations. There is no committed schedule or verified performance estimate in the current project records.
