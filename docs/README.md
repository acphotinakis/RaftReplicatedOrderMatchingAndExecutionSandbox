# System Documentation

This directory contains the formal specifications, foundational literature, market data schemas, milestone plans, and project archives for the **Raft-Replicated Order Matching and Execution Sandbox**.

---

## Documentation Hierarchy & Authority

| Tier | Directory | Purpose & Authority |
| :--- | :--- | :--- |
| **Tier 1: Core System Specifications** | [`specs/`](specs/) | **Normative.** The sole source of truth for architecture, consensus, execution, experimental plans, and non-goals. |
| **Tier 2: Market Data Contracts** | [`market-data/`](market-data/) | OpenAPI specifications, schema references, and sample payloads for Alpaca ingestion. |
| **Tier 3: Foundational Literature** | [`research/`](research/) | Peer-reviewed distributed systems literature (PDFs and Markdown transcripts). |
| **Tier 4: Milestone Packages** | [`milestones/`](milestones/) | Active and planned milestones, task maps, architecture decisions (ADRs), and task packages. |
| **Tier 5: Historical Archive** | [`archive/`](archive/) | Initial project charters, early technology evaluations, and superseded brainstorming notes (non-normative). |

---

## 1. Core Specifications (`specs/`)

Every development or planning activity must align with these specifications:

* **[Architecture](specs/architecture.md):** Canonical system topology, vocabulary, the five core system guarantees (`G1`–`G5`), and the authoritative decision register (`D-01`…`D-16`).
* **[Restricted Raft Design](specs/raft-design.md):** Algorithmic specification of the pure `RaftCore` state machine following Ongaro & Ousterhout (Figure 2), term management, election restrictions, log repair, and safety invariants (`R1`–`R11`).
* **[Execution Model](specs/execution-model.md):** Specification of the deterministic Central Limit Order Book (CLOB), integer tick ($10^{-4}$ USD) matching, cash/position accounting, replicated client session deduplication, and SHA-256 state hashing.
* **[Experiments & Evaluation Plan](specs/experiments.md):** Comprehensive test matrix detailing the 17 numbered fault scenarios (`F01`–`F16` current, `F17` deferred), 4 performance baselines (`B1`–`B4`), metrics collection, the per-applied-index digest protocol, and the state verification harness.
* **[Limitations & Evidence Boundaries](specs/limitations.md):** Explicit failure model assumptions (Crash-Recovery), formal verification limits, non-goals, and deferred features.
* **[Sequence Diagram](specs/sequence-diagram.mmd):** Visual sequence diagram illustrating client request flow, leader append, replication, state machine apply, and commit acknowledgement.

---

## 2. Market Data Pipeline (`market-data/`)

* **[Market Data Overview](market-data/README.md):** Overview of historical SPY data ingestion, rate limiting, and Hive-partitioned Parquet storage.
* **[Historical Bars](market-data/historical-bars.md):** 1-minute aggregate bar format.
* **[Historical Quotes](market-data/historical-quotes.md):** Best Bid/Offer (NBBO) quote streams.
* **[Historical Trades](market-data/historical-trades.md):** Trade tick execution stream.
* **[Samples](market-data/samples/):** Sample JSON responses and the fetch script (`pull_data.sh`).

---

## 3. Foundational Research (`research/`)

* **Ongaro & Ousterhout (2014):** *In Search of an Understandable Consensus Algorithm* ([PDF](research/ongaro2014-raft.pdf)).
* **Ongaro (2014 Dissertation):** *Consensus: Bridging Theory and Practice* ([PDF](research/ongaro2014-thesis.pdf) | [Markdown](research/markdown/ongaro2014-thesis.md)).
* **Schneider (1990):** *Implementing Fault-Tolerant Services Using the State Machine Approach* ([PDF](research/schneider1990-rsm.pdf) | [Markdown](research/markdown/schneider1990-rsm.md)).
* **Gjengset (2016):** *Students' Guide to Raft* ([PDF](research/gjengset2016-raft-guide.pdf) | [Markdown](research/markdown/gjengset2016-raft-guide.md)).
* **Huang et al. (2020):** *TiDB: A Raft-based HTAP Database* ([PDF](research/tidb-raft-htap.pdf) | [Markdown](research/markdown/tidb-raft-htap.md)).
* **Howard et al. (2020):** *Paxos vs Raft: Have we reached consensus?* ([PDF](research/paxos-vs-raft.pdf) | [Markdown](research/markdown/paxos-vs-raft.md)).

---

## 4. Milestone Planning (`milestones/`)

All planned engineering phases reside under `milestones/<milestone-id>-<slug>/`, containing:
* `README.md` (Milestone brief, goal, scope, exit criteria).
* `TASK-MAP.md` (Decomposition table, dependency DAG, risk matrix).
* `decisions/` (Architecture Decision Records; present under m00 only).
* `tasks/<task-id>-<slug>/` (Task packages with agreeing `TASK.md` and `PLAN.md`;
  `REPORT.md` and `evidence/` appear only after an implementer or verifier runs
  and are never fabricated by planning).

Detailed `design/` directories are optional and currently exist in no milestone;
when a milestone adds one, this list gains that path. No example milestone package
is archived in this repository, and no `REPORT.md` exists yet.

---

## 5. Coursework & Administration

* **[Course Syllabus](course-syllabus.pdf):** CSCI 652 Distributed Systems (Prof. Mohan Kumar) syllabus, deliverables, and project milestones.
