------------------------------ MODULE raft ------------------------------
EXTENDS Naturals, Sequences, FiniteSets, TLC

CONSTANTS
    Nodes,          \* Fixed 3-node cluster {n1, n2, n3}
    MaxTerm,        \* Bounded term ceiling
    MaxLogLen,      \* Bounded log length ceiling
    Clients,        \* Bounded client IDs
    MaxSeq,         \* Bounded per-client sequence ceiling
    Commands,       \* Bounded command payloads
    MaxCrashes      \* Bounded crash/restart count across cluster

VARIABLES
    currentTerm,    \* [Nodes -> 0..MaxTerm]
    votedFor,       \* [Nodes -> Nodes \cup {Nil}]
    log,            \* [Nodes -> Seq(Entry)]
    state,          \* [Nodes -> {Follower, Candidate, Leader}]
    commitIndex,    \* [Nodes -> 0..MaxLogLen]
    lastApplied,    \* [Nodes -> 0..MaxLogLen]
    votesGranted,   \* [Nodes -> SUBSET Nodes]
    nextIndex,      \* [Nodes -> [Nodes -> 1..(MaxLogLen + 1)]]
    matchIndex,     \* [Nodes -> [Nodes -> 0..MaxLogLen]]
    messages,       \* Set of in-flight RPCs (duplication/reordering/loss abstraction)
    committedHistory, \* Set of [index |-> i, term |-> t] ever committed (for R4)
    appliedLog,     \* [Nodes -> Seq(Entry)]
    sessionLastSeq, \* [Nodes -> [Clients -> 0..MaxSeq]]
    executedCount,  \* [Nodes -> [Clients -> [1..MaxSeq -> Nat]]]
    crashCount      \* Number of CrashAndRestart events executed

vars == <<
    currentTerm, votedFor, log, state, commitIndex, lastApplied,
    votesGranted, nextIndex, matchIndex, messages, committedHistory,
    appliedLog, sessionLastSeq, executedCount, crashCount
>>

Nil == "Nil"
Follower == "Follower"
Candidate == "Candidate"
Leader == "Leader"

Quorum == {Q \in SUBSET Nodes : Cardinality(Q) * 2 > Cardinality(Nodes)}
Min(a, b) == IF a <= b THEN a ELSE b
Max(a, b) == IF a >= b THEN a ELSE b
LastTerm(xlog) == IF Len(xlog) = 0 THEN 0 ELSE xlog[Len(xlog)].term

NoopEntry(t) == [term |-> t, kind |-> "Noop", client |-> Nil, seq |-> 0, cmd |-> "Noop"]
CmdEntry(t, c, s, cmd) == [term |-> t, kind |-> "Cmd", client |-> c, seq |-> s, cmd |-> cmd]

Send(m) == messages' = messages \cup {m}
Reply(req, resp) == messages' = (messages \ {req}) \cup {resp}
Consume(m) == messages' = messages \ {m}

LogUpToDate(cLastTerm, cLastIdx, v) ==
    \/ cLastTerm > LastTerm(log[v])
    \/ /\ cLastTerm = LastTerm(log[v])
       /\ cLastIdx >= Len(log[v])

Init ==
    /\ currentTerm = [n \in Nodes |-> 0]
    /\ votedFor = [n \in Nodes |-> Nil]
    /\ log = [n \in Nodes |-> <<>>]
    /\ state = [n \in Nodes |-> Follower]
    /\ commitIndex = [n \in Nodes |-> 0]
    /\ lastApplied = [n \in Nodes |-> 0]
    /\ votesGranted = [n \in Nodes |-> {}]
    /\ nextIndex = [n \in Nodes |-> [m \in Nodes |-> 1]]
    /\ matchIndex = [n \in Nodes |-> [m \in Nodes |-> 0]]
    /\ messages = {}
    /\ committedHistory = {}
    /\ appliedLog = [n \in Nodes |-> <<>>]
    /\ sessionLastSeq = [n \in Nodes |-> [c \in Clients |-> 0]]
    /\ executedCount = [n \in Nodes |-> [c \in Clients |-> [s \in 1..MaxSeq |-> 0]]]
    /\ crashCount = 0

\* Node n starts an election in currentTerm[n] + 1 <= MaxTerm
Timeout(n) ==
    /\ state[n] \in {Follower, Candidate}
    /\ currentTerm[n] < MaxTerm
    /\ LET newTerm == currentTerm[n] + 1
       IN /\ currentTerm' = [currentTerm EXCEPT ![n] = newTerm]
          /\ state' = [state EXCEPT ![n] = Candidate]
          /\ votedFor' = [votedFor EXCEPT ![n] = n]
          /\ votesGranted' = [votesGranted EXCEPT ![n] = {n}]
          /\ messages' = messages \cup {
                [type |-> "RequestVote", term |-> newTerm, from |-> n, to |-> m,
                 lastLogIndex |-> Len(log[n]), lastLogTerm |-> LastTerm(log[n])]
                : m \in Nodes \ {n}
             }
    /\ UNCHANGED <<log, commitIndex, lastApplied, nextIndex, matchIndex,
                   committedHistory, appliedLog, sessionLastSeq, executedCount, crashCount>>

HandleRequestVoteRequest(m) ==
    /\ m.type = "RequestVote"
    /\ LET n == m.to
           grant == /\ m.term >= currentTerm[n]
                    /\ (votedFor[n] = Nil \/ votedFor[n] = m.from \/ m.term > currentTerm[n])
                    /\ LogUpToDate(m.lastLogTerm, m.lastLogIndex, n)
       IN /\ IF m.term > currentTerm[n]
             THEN /\ currentTerm' = [currentTerm EXCEPT ![n] = m.term]
                  /\ state' = [state EXCEPT ![n] = Follower]
                  /\ votedFor' = [votedFor EXCEPT ![n] = IF grant THEN m.from ELSE Nil]
             ELSE /\ UNCHANGED <<currentTerm, state>>
                  /\ IF grant /\ votedFor[n] = Nil
                     THEN votedFor' = [votedFor EXCEPT ![n] = m.from]
                     ELSE UNCHANGED votedFor
          /\ Reply(m, [type |-> "VoteResponse",
                       term |-> Max(m.term, currentTerm[n]),
                       from |-> n,
                       to |-> m.from,
                       granted |-> grant])
    /\ UNCHANGED <<log, commitIndex, lastApplied, votesGranted, nextIndex, matchIndex,
                   committedHistory, appliedLog, sessionLastSeq, executedCount, crashCount>>

HandleRequestVoteResponse(m) ==
    /\ m.type = "VoteResponse"
    /\ LET n == m.to
       IN IF m.term > currentTerm[n]
          THEN /\ currentTerm' = [currentTerm EXCEPT ![n] = m.term]
               /\ state' = [state EXCEPT ![n] = Follower]
               /\ votedFor' = [votedFor EXCEPT ![n] = Nil]
               /\ UNCHANGED <<votesGranted, log, nextIndex, matchIndex>>
          ELSE /\ state[n] = Candidate
               /\ m.term = currentTerm[n]
               /\ m.granted
               /\ LET newVotes == votesGranted[n] \cup {m.from}
                  IN /\ votesGranted' = [votesGranted EXCEPT ![n] = newVotes]
                     /\ IF newVotes \in Quorum
                        THEN /\ state' = [state EXCEPT ![n] = Leader]
                             /\ IF Len(log[n]) < MaxLogLen
                                THEN log' = [log EXCEPT ![n] = Append(log[n], NoopEntry(currentTerm[n]))]
                                ELSE UNCHANGED log
                             /\ nextIndex' = [nextIndex EXCEPT ![n] = [p \in Nodes |-> Len(log'[n]) + 1]]
                             /\ matchIndex' = [matchIndex EXCEPT ![n] = [p \in Nodes |-> IF p = n THEN Len(log'[n]) ELSE 0]]
                        ELSE UNCHANGED <<state, log, nextIndex, matchIndex>>
               /\ UNCHANGED <<currentTerm, votedFor>>
    /\ Consume(m)
    /\ UNCHANGED <<commitIndex, lastApplied, committedHistory, appliedLog, sessionLastSeq, executedCount, crashCount>>

\* Leader proposes a client command (possibly a retry with same client & seq)
ClientRequest(n, c, s, cmd) ==
    /\ state[n] = Leader
    /\ Len(log[n]) < MaxLogLen
    /\ log' = [log EXCEPT ![n] = Append(log[n], CmdEntry(currentTerm[n], c, s, cmd))]
    /\ matchIndex' = [matchIndex EXCEPT ![n][n] = Len(log'[n])]
    /\ UNCHANGED <<currentTerm, votedFor, state, commitIndex, lastApplied,
                   votesGranted, nextIndex, messages, committedHistory,
                   appliedLog, sessionLastSeq, executedCount, crashCount>>

\* Leader sends AppendEntries to peer p
AppendEntries(n, p) ==
    /\ state[n] = Leader
    /\ n # p
    /\ LET prevIdx == nextIndex[n][p] - 1
           prevTerm == IF prevIdx = 0 THEN 0 ELSE log[n][prevIdx].term
           entries == IF nextIndex[n][p] <= Len(log[n])
                      THEN SubSeq(log[n], nextIndex[n][p], Len(log[n]))
                      ELSE <<>>
       IN Send([type |-> "AppendEntries",
                term |-> currentTerm[n],
                from |-> n,
                to |-> p,
                prevLogIndex |-> prevIdx,
                prevLogTerm |-> prevTerm,
                entries |-> entries,
                leaderCommit |-> commitIndex[n]])
    /\ UNCHANGED <<currentTerm, votedFor, log, state, commitIndex, lastApplied,
                   votesGranted, nextIndex, matchIndex, committedHistory,
                   appliedLog, sessionLastSeq, executedCount, crashCount>>

HandleAppendEntriesRequest(m) ==
    /\ m.type = "AppendEntries"
    /\ LET n == m.to
       IN IF m.term < currentTerm[n]
          THEN /\ Reply(m, [type |-> "AppendResponse", term |-> currentTerm[n], from |-> n, to |-> m.from,
                            success |-> FALSE, matchIndex |-> 0])
               /\ UNCHANGED <<currentTerm, votedFor, log, state, commitIndex>>
          ELSE /\ currentTerm' = [currentTerm EXCEPT ![n] = m.term]
               /\ state' = [state EXCEPT ![n] = Follower]
               /\ votedFor' = IF m.term > currentTerm[n] THEN [votedFor EXCEPT ![n] = Nil] ELSE votedFor
               /\ LET logOk == \/ m.prevLogIndex = 0
                               \/ /\ m.prevLogIndex <= Len(log[n])
                                  /\ log[n][m.prevLogIndex].term = m.prevLogTerm
                  IN IF ~logOk
                     THEN /\ Reply(m, [type |-> "AppendResponse", term |-> m.term, from |-> n, to |-> m.from,
                                       success |-> FALSE, matchIndex |-> 0])
                          /\ UNCHANGED <<log, commitIndex>>
                     ELSE /\ LET needsUpdate ==
                                     \E k \in 1..Len(m.entries) :
                                         \/ m.prevLogIndex + k > Len(log[n])
                                         \/ log[n][m.prevLogIndex + k].term # m.entries[k].term
                                 prefix == IF m.prevLogIndex = 0 THEN <<>> ELSE SubSeq(log[n], 1, m.prevLogIndex)
                                 newLog == IF needsUpdate THEN prefix \o m.entries ELSE log[n]
                             IN /\ log' = [log EXCEPT ![n] = newLog]
                                /\ commitIndex' = [commitIndex EXCEPT ![n] = Max(commitIndex[n], Min(m.leaderCommit, Len(newLog)))]
                                /\ Reply(m, [type |-> "AppendResponse", term |-> m.term, from |-> n, to |-> m.from,
                                             success |-> TRUE, matchIndex |-> Len(newLog)])
    /\ UNCHANGED <<lastApplied, votesGranted, nextIndex, matchIndex, committedHistory,
                   appliedLog, sessionLastSeq, executedCount, crashCount>>

HandleAppendEntriesResponse(m) ==
    /\ m.type = "AppendResponse"
    /\ LET n == m.to
       IN IF m.term > currentTerm[n]
          THEN /\ currentTerm' = [currentTerm EXCEPT ![n] = m.term]
               /\ state' = [state EXCEPT ![n] = Follower]
               /\ votedFor' = [votedFor EXCEPT ![n] = Nil]
               /\ UNCHANGED <<nextIndex, matchIndex>>
          ELSE /\ state[n] = Leader
               /\ m.term = currentTerm[n]
               /\ IF m.success
                  THEN /\ matchIndex' = [matchIndex EXCEPT ![n][m.from] = Max(@, m.matchIndex)]
                       /\ nextIndex' = [nextIndex EXCEPT ![n][m.from] = Max(@, m.matchIndex + 1)]
                  ELSE /\ nextIndex' = [nextIndex EXCEPT ![n][m.from] = Max(1, @ - 1)]
                       /\ UNCHANGED matchIndex
               /\ UNCHANGED <<currentTerm, votedFor, state>>
    /\ Consume(m)
    /\ UNCHANGED <<log, commitIndex, lastApplied, votesGranted,
                   committedHistory, appliedLog, sessionLastSeq, executedCount, crashCount>>

\* Leader advances commitIndex using current-term majority rule
AdvanceCommitIndex(n) ==
    /\ state[n] = Leader
    /\ \E idx \in (commitIndex[n] + 1)..Len(log[n]) :
        /\ log[n][idx].term = currentTerm[n]
        /\ ({p \in Nodes : matchIndex[n][p] >= idx} \cup {n}) \in Quorum
        /\ commitIndex' = [commitIndex EXCEPT ![n] = idx]
        /\ committedHistory' = committedHistory \cup
            {[index |-> k, term |-> log[n][k].term] : k \in (commitIndex[n] + 1)..idx}
    /\ UNCHANGED <<currentTerm, votedFor, log, state, lastApplied, votesGranted,
                   nextIndex, matchIndex, messages, appliedLog, sessionLastSeq, executedCount, crashCount>>

\* Apply committed entry in index order with idempotency deduplication
ApplyEntry(n) ==
    /\ lastApplied[n] < commitIndex[n]
    /\ LET nextIdx == lastApplied[n] + 1
           entry == log[n][nextIdx]
       IN /\ lastApplied' = [lastApplied EXCEPT ![n] = nextIdx]
          /\ appliedLog' = [appliedLog EXCEPT ![n] = Append(@, entry)]
          /\ IF entry.kind = "Cmd" /\ entry.seq = sessionLastSeq[n][entry.client] + 1
             THEN /\ sessionLastSeq' = [sessionLastSeq EXCEPT ![n][entry.client] = entry.seq]
                  /\ executedCount' = [executedCount EXCEPT ![n][entry.client][entry.seq] = @ + 1]
             ELSE UNCHANGED <<sessionLastSeq, executedCount>>
    /\ UNCHANGED <<currentTerm, votedFor, log, state, commitIndex,
                   votesGranted, nextIndex, matchIndex, messages, committedHistory, crashCount>>

\* Modeled crash/restart preserving synchronized durable state (currentTerm, votedFor, log)
CrashAndRestart(n) ==
    /\ crashCount < MaxCrashes
    /\ (state[n] # Follower \/ commitIndex[n] > 0 \/ lastApplied[n] > 0 \/ votesGranted[n] # {})
    /\ crashCount' = crashCount + 1
    /\ state' = [state EXCEPT ![n] = Follower]
    /\ commitIndex' = [commitIndex EXCEPT ![n] = 0]
    /\ lastApplied' = [lastApplied EXCEPT ![n] = 0]
    /\ votesGranted' = [votesGranted EXCEPT ![n] = {}]
    /\ nextIndex' = [nextIndex EXCEPT ![n] = [p \in Nodes |-> 1]]
    /\ matchIndex' = [matchIndex EXCEPT ![n] = [p \in Nodes |-> 0]]
    /\ appliedLog' = [appliedLog EXCEPT ![n] = <<>>]
    /\ sessionLastSeq' = [sessionLastSeq EXCEPT ![n] = [c \in Clients |-> 0]]
    /\ executedCount' = [executedCount EXCEPT ![n] = [c \in Clients |-> [s \in 1..MaxSeq |-> 0]]]
    /\ UNCHANGED <<currentTerm, votedFor, log, messages, committedHistory>>

\* Message loss abstraction
DropMessage(m) ==
    /\ m \in messages
    /\ messages' = messages \ {m}
    /\ UNCHANGED <<currentTerm, votedFor, log, state, commitIndex, lastApplied,
                   votesGranted, nextIndex, matchIndex, committedHistory,
                   appliedLog, sessionLastSeq, executedCount, crashCount>>

Next ==
    \/ \E n \in Nodes : Timeout(n)
    \/ \E m \in messages : HandleRequestVoteRequest(m)
    \/ \E m \in messages : HandleRequestVoteResponse(m)
    \/ \E n \in Nodes, c \in Clients, s \in 1..MaxSeq, cmd \in Commands : ClientRequest(n, c, s, cmd)
    \/ \E n, p \in Nodes : AppendEntries(n, p)
    \/ \E m \in messages : HandleAppendEntriesRequest(m)
    \/ \E m \in messages : HandleAppendEntriesResponse(m)
    \/ \E n \in Nodes : AdvanceCommitIndex(n)
    \/ \E n \in Nodes : ApplyEntry(n)
    \/ \E n \in Nodes : CrashAndRestart(n)
    \/ \E m \in messages : DropMessage(m)

Spec == Init /\ [][Next]_vars

Symmetry == Permutations(Nodes)

StateConstraint == Cardinality(messages) <= 2

\* ---------------------------------------------------------------------------
\* Safety Invariants (raft-design.md §11, execution-model.md §7)
\* ---------------------------------------------------------------------------

TypeOK ==
    /\ currentTerm \in [Nodes -> 0..MaxTerm]
    /\ votedFor \in [Nodes -> Nodes \cup {Nil}]
    /\ state \in [Nodes -> {Follower, Candidate, Leader}]
    /\ commitIndex \in [Nodes -> 0..MaxLogLen]
    /\ lastApplied \in [Nodes -> 0..MaxLogLen]

\* R1: At most one leader per term
R1_ElectionSafety ==
    \A n1, n2 \in Nodes :
        (state[n1] = Leader /\ state[n2] = Leader /\ currentTerm[n1] = currentTerm[n2]) => n1 = n2

\* R3: Log Matching
R3_LogMatching ==
    \A n1, n2 \in Nodes, i \in 1..MaxLogLen :
        (i <= Len(log[n1]) /\ i <= Len(log[n2]) /\ log[n1][i].term = log[n2][i].term)
        => SubSeq(log[n1], 1, i) = SubSeq(log[n2], 1, i)

\* R4: Leader Completeness
R4_LeaderCompleteness ==
    \A n \in Nodes, ch \in committedHistory :
        (state[n] = Leader /\ currentTerm[n] >= ch.term)
        => (ch.index <= Len(log[n]) /\ log[n][ch.index].term = ch.term)

\* R5 / G1: State Machine Safety
R5_StateMachineSafety ==
    \A n1, n2 \in Nodes, i \in 1..MaxLogLen :
        (i <= lastApplied[n1] /\ i <= lastApplied[n2]) => appliedLog[n1][i] = appliedLog[n2][i]

\* R8: Non-decreasing log terms and last_log_term <= currentTerm
R8_LogMonotonicity ==
    \A n \in Nodes :
        /\ LastTerm(log[n]) <= currentTerm[n]
        /\ \A i \in 2..Len(log[n]) : log[n][i - 1].term <= log[n][i].term

\* R10: lastApplied <= commitIndex and contiguous apply
R10_ApplyOrder ==
    \A n \in Nodes :
        /\ lastApplied[n] <= commitIndex[n]
        /\ Len(appliedLog[n]) = lastApplied[n]

\* G4 / A8: Effectively-once logical execution per (client, sequence)
G4_EffectivelyOnce ==
    \A n \in Nodes, c \in Clients, s \in 1..MaxSeq :
        executedCount[n][c][s] <= 1

\* Deliberately violated invariant used ONLY by negative-test verification
DeliberateFalseInvariant ==
    \A n \in Nodes : currentTerm[n] = 0

=============================================================================
