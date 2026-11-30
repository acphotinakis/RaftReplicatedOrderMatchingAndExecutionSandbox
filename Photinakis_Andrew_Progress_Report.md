# Project Progress Report 1 – Raft Order Matching & Execution Sandbox

Professor Mohan Kumar
Andrew Photinakis
November 30, 2026

# Project background and objective

This project studies whether three computers running the Raft consensus algorithm can maintain identical copies of a simplified trading system when a leader fails, messages are delayed or lost, and failed nodes recover. The trading system accepts historical market events and orders, matches eligible orders, and tracks account balances and positions. The central question is whether the replicas can agree both on the sequence of events and on the resulting financial state.

The project has implemented the core trading logic, the core Raft algorithm, and a repeatable simulator that connects them. Selected simulated failure tests pass. The next major steps are to finish checking a formal model, implement disk-backed recovery, run the system as three actual node processes, and conduct the final experiments. The project has not yet demonstrated durable recovery or real-process failover.

# Why this problem matters

A trading system changes state whenever an order is accepted or matched. If a leader crashes immedeiately after executing an order, a client may not know whether the order succeeded and may retry it. A replacement leader must not lose a previously confirmed order or execute the same logical order twice. At the same time, every replica needs to reach the same balances, positions, and outstanding orders.

Raft addresses agreement on an ordered log of commands. It does not, by itself, guarantee that application code will produce identical results on every node or that disks truly preserve acknowledged data. This project combines consensus with a deliberately deterministic application and tests these separate pieces together. The goal is to evaluate the guarantees under stated assumptions, not claim that Raft eliminates every possible failure.

# How the proposed system works

The system has three designated nodes. One acts as leader and receives commands and it sends proposed log entries to the other two. An entry can be committed when the Raft rules are satisfied and a majority has replicated it. With three nodes, a majority is two. Once committed, entries are applied in order to each node's copy of the trading state. If the leader fails, the remaining two nodes can elect a replacement. If two nodes are unavailable, the cluster cannot form a majority and must stop making progress until one returns.

The intended path for a historical market event or client order is:

1. Prepare the market event or order in a consistent, exact representation.
2. Submit it to the current leader and replicate it through the Raft log.
3. Apply it to the matching engine and portfolio only after it is committed.
4. Compare compact summaries, called digests, of the replicas logs and state at the same applied log position. Matching digests provide a practical check for divergence.

Prices and cash use integer units of $0.0001 and quantities use whole-share units. This avoids floating-point rounding differences in the core calculations. Each client request also has a client ID and sequence number. If a response is lost, the client can retry the same request, and the replicated session records can return the original outcome instead of executing it again. This is an effectively-one logical execution goal, subject to the client reusing the same ID, sequence number, and request contents. 

The cluster has a fixed membership, which means its three node identities don't change during an experiment. Restarting a node with its preserved state is within the intended failure model, which is automatically replacing it with a blank node or changing cluster membership is not. Three nodes are sufficient to study majority agreement and recovery from one unavailable node, but don't represent the performance or membership-management behavior of larger clusters. 

# Research Objectives

The planned experiements evaulate fived related properties: 

1. Log agreement: nodes don't disagree about committed commands at the same log position
2. Deterministic application: Nodes applying the same committed sequence produce the same orders, balances, and positions
3. Durability: a successfully acknowledged request remains recoverable after failures, within the assumed storage failure model
4. Retry safety: a repeated logical request doesn't create an additional trade or other duplicate effect
5. Conditional progress: the system can resume committing work when a majority can communicate and the network is stable. It doesn't promise progress without a majority. 

A further objective is to measure the performance cost of consensus and durable storage. These are questions to investigate. At the moment, the current results do not establish all five properties for the complete deployed system. I'm working towards that. 

# Project Progress by milestones

## System rules and interfaces

Status: completed

1. Project defined commands and responses used by trading system and boundary between Raft algo and code that performs storage, networking, and application work
2. Core produces requests for outside effects and waits for completion where ordering matters

This separation makes the algorithm easier to test under controlled failures and establishes the groundwork for ensuring that data is persisted before dependent responses are sent. 

## Historical data and repeatable inputs

Status: completed

1. Earlier phase of project build tools to download historical market data from Alpaca, save data in CSV and partitioned Parquet files, and plot bars, quotes, and trades.
2. Subsequent work added conversion of source records into exact integer-valued events, verified trace files, and a manifest describing the trace
3. A bar adapter defined when information from an OHLCV bar becomes available, helping prevent a strategy from seeing future information. 

There is an important input limit that remains (figuring this out later): 
1. if a price was already rounded into a binary floating-point value, the exact original decimal cannot always be reconstructed.
   1. for example, if the original data says a price is $10.1234, storing it using binary floating-point may represent its value close to, but not exactly, 10.1234. 
2. So to handle this: exact replay needs to preserve decimal input or reject data whose original precision can't be established. 

## Matching and account state 

Status: completed

1. The trading engine includes a limit-order book, matching against eligible liquidity, cash and share reservations, settlement, and portfolio accounting.
2. Also records client sessions and prior outcomes for retry handling
3. Digests summarize the state and log in a consistent form, allowing comparisons across replicates

Note that this is simplified compared to real market models. Meaning, it doesn't implement order cancellation execution. The prupose is to provide a concrete state machine whose correctness can be examined under consensus and failure.

## Raft consensus core 

Status: implemented but I need to verify

The core now includes leader elections, seeded election timing, votes and terms, replication of log entries, repair of conflicting uncommitted entries, rules for commitment, and ordered delivery to the application. This separates decision-making from real network and disk ops.

## Simulation and formal modeling

Status: partially complete, this is where I'm spending most of my time right now

1. A deterministic simulator connects three copies of the consensus core and app with a simulated network and memory-backed storage. 
2. A fixed random seed makes a run repeatable
3. An observer checks recorded protocol and app invariants and compares replica histories
4. Simulator includes a client that retries requests after failures. 

Integration tests include agreement at matching log positions, retry after a lost response and leader failure, unrealiable message delivery, and inability to commit after loss of quorum. The fault tests cover crash points, partitions, stale candidates, dropped/delayed messages, repair of divergent uncommitted entries, quorum loss, and repeatability. These tests use simulated storage, therefore, don't establish that disk writes survive a real crash (noted this for later parts of the project).

A abstract model was written in TLA+, which is used to describe system behavior, and checked with its TLC model checker. It's being used because distributed failures are hard to cover with normal tests. A test in this project checks a scenario. A bounded model checker will systematically explore possible event sequences within its limits. This provides the project another way to examine questions such as whether nodes can disagree about committed entries or whether retry handling preserves the safety properties. 

## Disk durability and recovery 

Status: not started

Next storage milestone will add a write-ahead log. This will be an ordered on-disk record of changes that nodes can recover after a crash. It will preserve essential Raft state, check records for corruption, and define how to handle an interrupted final write. I've mapped out tests around failures during writing, synchronication, truncation, and restart. 

This work will test whether an acknowledged request can be recovered after a process crash. The durability guarantee assumes that the operating system and storage device correctly save data when the program requests synchronization.

## Real three-node cluster

Status: not started

The project must then run the three node processes with real network communication, connect them to durable storage, and add a client that replays market data and executes a trading strategy. I've planned tests that include killing a leader, retrying a request whose response was lost, allowing an offline follower to catch up, losing quorum, and restarting nodes from disk. 

I'm working on choosing how the project will implement how separate nodes exchange messages. The real-cluster tests also require the simulated system and durable storage to be ready, so nodes can communicate, survive crashes, and recover their saved state.

## Experimental evaluation and final report

Status: not started

This final phase will collect reproducible correctness results and compare four planned configurations: 
1. in-memory matching engine alone
2. a single node with durable storage
3. three communicating Raft nodes with memory-only storage
4. three Raft nodes with durable storage

These comparisons separate the costs of matching, disk persistence, and replication. I've planned measurements to include throughput and latency, including slow requests during disruption. 

# Currents blockers
1. network design choice: a transport and message format selected before real-node communication layer can be completed
2. evidence coversage: passing chose simulation scenarios doesn't cover all possible execution. Real-process experiments and storage tests are needed (and planned) to complement simulation and the abstract model
3. scope and realism: project targets Raft consensus among three fixed members, it doesn't support changing membership or using snapshots to compact the log. These don't prevent leader elections or agreement, but the log will grow and recovery may take longer over time. 
# What I'm working on now (immediate priorities)
1. complete and review TLC model checker
2. implement and test durable log and recovery path
3. figure out network transport then integrate and test a real clsuter 
4. run correctness and performance experiments and report results with assumptions and limits
