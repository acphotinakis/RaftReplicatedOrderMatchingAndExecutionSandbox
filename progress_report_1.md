# Project Progress Report 1

**Prepared for:** Professor Kumar  
**Date:** November 30, 2026  
**Status reviewed through:** November 27, 2026

## Project background and objective

This CSCI 652 research project investigates whether a fixed, three-node Raft cluster can replicate a deterministic order-matching and portfolio state machine so that replicas agree despite leader failure, unreliable communication, and recovery. Historical market data supplies repeatable input; prices and cash are represented in integer ticks and quantities in integer lots to avoid replica differences caused by floating-point arithmetic. The intended result is an experimentally supported assessment of log agreement, identical application state, durability of acknowledged requests, effectively-once logical execution on retry, and progress when a majority can communicate.

The system is a research sandbox, not a production exchange or brokerage. Its assumptions include non-malicious crash/recovery failures and a fixed membership. Losing two of three nodes prevents progress; liveness depends on a communicating majority and sufficiently stable network conditions.

## Current status

The project has working market-data, matching, Raft-core, and deterministic simulation components. The contracts, market-data preparation, and deterministic execution milestones are accepted. The Raft consensus core and its integration into a simulator are implemented and have recorded verification. The simulation fault tests passed, but the formal-model check has **not completed**, so the fault-simulation and formal-modeling milestone is not yet fully verified. The project has not yet demonstrated durable recovery or failover across three real node processes.

## Work completed

- **Market-data foundation:** Earlier commits added Alpaca historical data ingestion, CSV/partitioned Parquet storage, and charts for bars, quotes, and trades.
- **System contracts and design decisions:** Defined shared commands, outcomes, integer units, and the interface between the pure Raft core and its effectful driver. Explicit persistence and application completion ordering provides a foundation for later durability work. All three tasks have recorded independent review and verification.
- **Repeatable market-data input:** Added exact market-event normalization, verified trace manifests and canonical request bytes, plus an OHLCV bar adapter with an explicit information-reveal schedule. All three tasks are marked accepted. Previously float-rounded data cannot automatically provide exact original decimal values, so exact replay requires a precision-preserving source or rejection.
- **Deterministic matching and portfolios:** Implemented the limit-order book, quote liquidity, reservations, settlement, and portfolio state. Replicated client sessions cache outcomes to handle retries; canonical state and log digests support comparison across replicas. All three tasks are marked accepted.
- **Raft consensus core:** Implemented seeded elections, voting and term persistence gates, log replication and divergent-suffix repair, current-term commit rules, leader no-op entries, and ordered application. The task reports document verification of the three increments.
- **Integration in simulation:** Built a seeded scheduler, simulated network and memory storage, invariant observer, cluster integration, and retrying client. The verification report records five passing cluster integration tests, including digest agreement, retry after response loss and leader failure, unreliable transport, and loss of quorum; eight scheduler/replay tests also passed.
- **Simulated failure tests:** The recorded independent verification reports 11 passing non-durable simulation tests covering crashes around append, replication and response, partitions, stale candidates, unreliable delivery, suffix repair, quorum loss, and repeatable seeded histories. These are supporting simulation results, not evidence of physical disk durability.
- **Formal model authored:** A bounded TLA+ model, configuration, and checking script were added. A deliberately false invariant was detected in the negative check. The main TLC run explored a large state space without a reported violation before cancellation, but did not finish; its log ends with about 366 million generated states, 42 million distinct states and 6 million still queued. This is not a completed model-checking pass, a proof of the Rust implementation, or task acceptance. The task report's earlier state count is a partial progress snapshot; the retained log contains later progress.

## Next steps

1. **Finish fault simulation and formal-model verification:** Complete the bounded formal-model check within practical resource limits, retain its final result and model assumptions, and obtain the separate model review and verification required by the task. Reconcile the milestone status documents with the evidence. Any change to model bounds must be documented and assessed for what it can establish.
2. **Durable storage and recovery:** Build the checksummed write-ahead log and hard-state persistence, validate torn-tail and corruption handling, and exercise crash failpoints and restart ordering. This work is needed before claiming that acknowledged commands survive real crashes.
3. **Real three-node cluster:** Implement the node runtime, network communication, market-data replay, and trading strategy integration; then run three real processes through leader failure, catch-up, quorum loss and restart. The choice of network transport and message format remains unresolved and must be settled before the node runtime and transport are implemented. This milestone depends on completing the simulation and durability work.
4. **Evaluation and final report:** Run the reproducible correctness campaign and controlled performance baselines, measure latency and throughput, and assemble the scientific report and demonstration. No final performance or end-to-end correctness results are established yet.

## Blockers, risks, and evidence limits

- **Formal verification remains open:** The TLC run was cancelled while millions of states remained queued. Completion, model review and verification are outstanding; the size of the state space is a practical resource concern, not evidence of an invariant violation.
- **Durability is not yet established:** Current cluster fault results use memory-backed simulation. Real filesystem behavior, synchronized writes, torn records and crash recovery remain to be implemented; the end-to-end durability claim requires the later real-process tests.
- **Network design decision:** The project must choose how nodes communicate and encode messages before the real-cluster transport is implemented. A bounded, length-prefixed message format is one proposal; no choice is recorded as accepted.
- **Claims must match the evidence:** Passing selected seeded scenarios does not cover all possible executions. The bounded formal model is an abstraction and cannot by itself establish implementation or storage correctness. Replica digest comparisons must be made at the same applied log index.
- **Scope limitations:** Snapshots and log compaction, dynamic membership, order cancellation, and live brokerage are outside the initial scope. The simplified synthetic quote and bar model also limits conclusions about realistic execution quality.

## How progress is being assessed

The project records implementation reports, automated test results, and independent review for individual pieces of work. The completed simulation tests provide evidence about selected, repeatable failure scenarios; they do not yet establish that the real system survives disk or process failures. The formal-model run remains unfinished, and the later real-cluster experiments and performance measurements are still needed to answer the full research question.
