//! Global invariant observer for deterministic simulation.
//!
//! Consumes `DigestRecord` histories per node and incarnation, verifies
//! cross-node parity at every shared applied index, and checks Raft safety
//! invariants `R1`–`R11` and application/portfolio invariants `A1`–`A8`
//! wherever the relevant state is observed.

use std::collections::BTreeMap;

use crate::{
    common::DigestRecord,
    execution::{
        book::OrderStatus,
        command::{Fill, Side},
        sessions::Sessions,
        state::AppState,
    },
    raft::{LogEntry, PersistToken},
};

/// Specific invariant or digest-history violation detected by [`GlobalObserver`].
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ObserverViolation {
    /// A node skipped one or more applied indexes in its digest history.
    #[error(
        "missing digest index on node {node_id} (incarnation {incarnation}): expected {expected}, got {actual}"
    )]
    MissingDigestIndex {
        /// Reporting node.
        node_id: u64,
        /// Reporting incarnation.
        incarnation: u64,
        /// Expected next contiguous index.
        expected: u64,
        /// Observed index.
        actual: u64,
    },

    /// A node emitted a duplicate or regressing index within the same incarnation.
    #[error(
        "non-monotonic applied index on node {node_id} (incarnation {incarnation}): last {last}, got {actual}"
    )]
    NonMonotonicAppliedIndex {
        /// Reporting node.
        node_id: u64,
        /// Reporting incarnation.
        incarnation: u64,
        /// Previously recorded index.
        last: u64,
        /// Observed index.
        actual: u64,
    },

    /// Two nodes (or incarnations) applied entries with different terms at the same index.
    #[error(
        "term mismatch at index {index}: node {node_a} has term {term_a}, node {node_b} has term {term_b}"
    )]
    TermMismatchAtIndex {
        /// Shared applied index.
        index: u64,
        /// First node.
        node_a: u64,
        /// Term on first node.
        term_a: u64,
        /// Second node.
        node_b: u64,
        /// Term on second node.
        term_b: u64,
    },

    /// Two nodes (or incarnations) disagree on `D_log` at the same applied index (R5/G1).
    #[error("log digest mismatch at index {index} between node {node_a} and node {node_b}")]
    LogDigestMismatch {
        /// Shared applied index.
        index: u64,
        /// First node.
        node_a: u64,
        /// Second node.
        node_b: u64,
    },

    /// Two nodes (or incarnations) disagree on `D_state` or component digests at the same index (G2).
    #[error("state digest mismatch at index {index} between node {node_a} and node {node_b}")]
    StateDigestMismatch {
        /// Shared applied index.
        index: u64,
        /// First node.
        node_a: u64,
        /// Second node.
        node_b: u64,
    },

    /// R1: More than one leader observed in the same Raft term.
    #[error("R1 violated: multiple leaders in term {term} (node {existing} and node {new_leader})")]
    ElectionSafety {
        /// Conflicting term.
        term: u64,
        /// Previously observed leader.
        existing: u64,
        /// Newly observed leader.
        new_leader: u64,
    },

    /// R2: A leader overwrote or truncated its own previously observed log entry.
    #[error("R2 violated: leader {node_id} in term {term} mutated entry at index {index}")]
    LeaderAppendOnly {
        /// Leader node.
        node_id: u64,
        /// Leadership term.
        term: u64,
        /// Mutated or missing index.
        index: u64,
    },

    /// R3: Two logs share `(index, term)` but differ in their prefix up to `index`.
    #[error(
        "R3 violated: log matching failed between node {node_a} and node {node_b} at index {mismatch_index} (prefix matched up to {matched_index})"
    )]
    LogMatching {
        /// First node.
        node_a: u64,
        /// Second node.
        node_b: u64,
        /// Shared `(index, term)` position.
        matched_index: u64,
        /// Earlier index where prefix diverged.
        mismatch_index: u64,
    },

    /// R4: An entry committed in an earlier term is missing from a later leader's log.
    #[error(
        "R4 violated: leader {leader} in term {leader_term} missing committed entry at index {index} (term {entry_term})"
    )]
    LeaderCompleteness {
        /// New leader node.
        leader: u64,
        /// New leader term.
        leader_term: u64,
        /// Missing committed index.
        index: u64,
        /// Entry's original term.
        entry_term: u64,
    },

    /// R6: A node's `current_term` decreased across observations or incarnations.
    #[error("R6 violated: node {node_id} term regressed from {previous} to {current}")]
    TermRegression {
        /// Node identifier.
        node_id: u64,
        /// Previously observed term.
        previous: u64,
        /// New lower term.
        current: u64,
    },

    /// R7: A node voted for two different candidates in the same term.
    #[error(
        "R7 violated: node {voter} double-voted in term {term} (for {first_candidate} then {second_candidate})"
    )]
    DoubleVote {
        /// Voting node.
        voter: u64,
        /// Election term.
        term: u64,
        /// First candidate voted for.
        first_candidate: u64,
        /// Conflicting candidate voted for.
        second_candidate: u64,
    },

    /// R8: Log terms are not non-decreasing, indexes are not contiguous, or `last_log_term > current_term`.
    #[error("R8 violated: {detail}")]
    LogMonotonicity {
        /// Specific R8 violation reason.
        detail: String,
    },

    /// R9: `commit_index` regressed or committed entries were truncated within an incarnation.
    #[error("R9 violated on node {node_id} (incarnation {incarnation}): {detail}")]
    CommitMonotonicity {
        /// Node identifier.
        node_id: u64,
        /// Incarnation identifier.
        incarnation: u64,
        /// Specific R9 violation reason.
        detail: String,
    },

    /// R10: `last_applied > commit_index` or apply skipped an index.
    #[error("R10 violated on node {node_id} (incarnation {incarnation}): {detail}")]
    ApplyOrder {
        /// Node identifier.
        node_id: u64,
        /// Incarnation identifier.
        incarnation: u64,
        /// Specific R10 violation reason.
        detail: String,
    },

    /// R11: A message or reply was emitted before its `PersistToken` completed synchronization.
    #[error("R11 violated on node {node_id}: send/reply depended on unsynced token {token:?}")]
    PersistenceBeforeVisibility {
        /// Node identifier.
        node_id: u64,
        /// Unsynchronized persistence token.
        token: PersistToken,
    },

    /// A1–A8: Economic, order-book, or session invariant failed.
    #[error("{invariant} violated: {detail}")]
    ApplicationInvariant {
        /// Invariant identifier (`A1`..`A8`).
        invariant: &'static str,
        /// Specific violation description.
        detail: String,
    },
}

/// Global invariant observer collecting per-node digest histories and protocol/economic checks.
#[derive(Debug, Clone, Default)]
pub struct GlobalObserver {
    /// Per-node retained digest history indexed by applied log index.
    digests: BTreeMap<u64, BTreeMap<u64, DigestRecord>>,
    /// Highest applied index seen per `(node_id, incarnation)`.
    last_applied_by_incarnation: BTreeMap<(u64, u64), u64>,
    /// R1: Term -> elected leader node.
    leaders: BTreeMap<u64, u64>,
    /// R2: `(node_id, term)` -> leader's observed log prefix.
    leader_logs: BTreeMap<(u64, u64), Vec<LogEntry>>,
    /// R4: Committed entries `(index -> (entry_term, commit_term, entry))`.
    committed_entries: BTreeMap<u64, (u64, u64, LogEntry)>,
    /// R6: Node -> highest observed `current_term`.
    node_terms: BTreeMap<u64, u64>,
    /// R7: `(voter, term)` -> candidate voted for.
    votes: BTreeMap<(u64, u64), u64>,
    /// R9: `(node_id, incarnation)` -> highest `commit_index`.
    commit_indexes: BTreeMap<(u64, u64), u64>,
    /// R10: `(node_id, incarnation)` -> highest `last_applied`.
    apply_progress: BTreeMap<(u64, u64), u64>,
    /// R11: `(node_id, token)` -> `true` once `PersistCompleted` observed.
    synced_tokens: BTreeMap<(u64, PersistToken), bool>,
    /// A8: Node -> last observed client session sequences.
    last_sessions: BTreeMap<u64, BTreeMap<u64, u64>>,
}

impl GlobalObserver {
    /// Creates an empty global observer.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the retained per-applied-index digest history for `node_id`.
    pub fn node_history(&self, node_id: u64) -> Option<&BTreeMap<u64, DigestRecord>> {
        self.digests.get(&node_id)
    }

    /// Records one `DigestRecord` for `(node_id, incarnation)` at `record.index`,
    /// rejecting gaps, intra-incarnation regressions, and any cross-node or
    /// cross-incarnation mismatch at the same index.
    pub fn record_digest(&mut self, record: DigestRecord) -> Result<(), ObserverViolation> {
        let key = (record.node_id, record.incarnation);
        if let Some(&last) = self.last_applied_by_incarnation.get(&key) {
            if record.index <= last {
                return Err(ObserverViolation::NonMonotonicAppliedIndex {
                    node_id: record.node_id,
                    incarnation: record.incarnation,
                    last,
                    actual: record.index,
                });
            }
            if record.index != last + 1 {
                return Err(ObserverViolation::MissingDigestIndex {
                    node_id: record.node_id,
                    incarnation: record.incarnation,
                    expected: last + 1,
                    actual: record.index,
                });
            }
        } else if record.index > 1 {
            return Err(ObserverViolation::MissingDigestIndex {
                node_id: record.node_id,
                incarnation: record.incarnation,
                expected: 1,
                actual: record.index,
            });
        }

        // Compare against every already-recorded node at the same index (including prior incarnation).
        for (&other_node, other_history) in &self.digests {
            if let Some(other) = other_history.get(&record.index) {
                compare_digest_records(&record, other)?;
            }
            let _ = other_node;
        }

        self.last_applied_by_incarnation.insert(key, record.index);
        self.digests
            .entry(record.node_id)
            .or_default()
            .insert(record.index, record);
        Ok(())
    }

    /// Verifies all shared applied indexes across all observed nodes and returns
    /// the highest common applied index (or `0` if fewer than 1 index is shared).
    pub fn verify_all_common_indexes(&self) -> Result<u64, ObserverViolation> {
        let mut nodes = self.digests.iter();
        let Some((&_first_id, first_hist)) = nodes.next() else {
            return Ok(0);
        };
        let mut max_common = 0u64;
        for (&index, rec_a) in first_hist {
            if index == 0 {
                continue;
            }
            let mut present_everywhere = true;
            for (_other_id, other_hist) in self.digests.iter().skip(1) {
                if let Some(rec_b) = other_hist.get(&index) {
                    compare_digest_records(rec_a, rec_b)?;
                } else {
                    present_everywhere = false;
                }
            }
            if present_everywhere && index > max_common {
                max_common = index;
            }
        }
        Ok(max_common)
    }

    /// R1: Observes that `node_id` is leader in `term`.
    pub fn observe_leader(&mut self, term: u64, node_id: u64) -> Result<(), ObserverViolation> {
        if let Some(&existing) = self.leaders.get(&term)
            && existing != node_id
        {
            return Err(ObserverViolation::ElectionSafety {
                term,
                existing,
                new_leader: node_id,
            });
        }
        self.leaders.insert(term, node_id);
        Ok(())
    }

    /// R4: Records an entry known to be committed in `commit_term`.
    pub fn record_committed_entry(&mut self, entry: LogEntry, commit_term: u64) {
        self.committed_entries
            .insert(entry.index, (entry.term, commit_term, entry));
    }

    /// R2 & R4: Observes a leader's log in `term`, checking append-only growth
    /// and completeness for all previously committed entries from earlier terms.
    pub fn observe_leader_log(
        &mut self,
        node_id: u64,
        term: u64,
        log: &[LogEntry],
    ) -> Result<(), ObserverViolation> {
        self.observe_leader(term, node_id)?;
        let key = (node_id, term);
        if let Some(prev) = self.leader_logs.get(&key) {
            if log.len() < prev.len() {
                return Err(ObserverViolation::LeaderAppendOnly {
                    node_id,
                    term,
                    index: log.len() as u64 + 1,
                });
            }
            for (old, new) in prev.iter().zip(log.iter()) {
                if old != new {
                    return Err(ObserverViolation::LeaderAppendOnly {
                        node_id,
                        term,
                        index: old.index,
                    });
                }
            }
        }
        self.leader_logs.insert(key, log.to_vec());

        // R4: Leader Completeness for entries committed in earlier terms.
        for (&idx, &(entry_term, commit_term, ref committed)) in &self.committed_entries {
            if term > commit_term {
                let present = idx > 0
                    && log
                        .get((idx - 1) as usize)
                        .is_some_and(|e| e.index == committed.index && e.term == committed.term);
                if !present {
                    return Err(ObserverViolation::LeaderCompleteness {
                        leader: node_id,
                        leader_term: term,
                        index: idx,
                        entry_term,
                    });
                }
            }
        }
        Ok(())
    }

    /// R3: Checks pairwise Log Matching across a set of node logs.
    pub fn check_log_matching(
        &self,
        logs: &BTreeMap<u64, &[LogEntry]>,
    ) -> Result<(), ObserverViolation> {
        let entries: Vec<(u64, &[LogEntry])> = logs.iter().map(|(&id, &l)| (id, l)).collect();
        for i in 0..entries.len() {
            for j in (i + 1)..entries.len() {
                let (node_a, log_a) = entries[i];
                let (node_b, log_b) = entries[j];
                let min_len = log_a.len().min(log_b.len());
                // Find highest shared index with matching term, then verify prefix.
                for k in (0..min_len).rev() {
                    if log_a[k].index == log_b[k].index && log_a[k].term == log_b[k].term {
                        for p in 0..=k {
                            if log_a[p] != log_b[p] {
                                return Err(ObserverViolation::LogMatching {
                                    node_a,
                                    node_b,
                                    matched_index: log_a[k].index,
                                    mismatch_index: log_a[p].index,
                                });
                            }
                        }
                        break;
                    }
                }
            }
        }
        Ok(())
    }

    /// R6: Observes a node's `current_term`, ensuring it never decreases across incarnations.
    pub fn observe_term(&mut self, node_id: u64, term: u64) -> Result<(), ObserverViolation> {
        if let Some(&prev) = self.node_terms.get(&node_id)
            && term < prev
        {
            return Err(ObserverViolation::TermRegression {
                node_id,
                previous: prev,
                current: term,
            });
        }
        self.node_terms.insert(node_id, term);
        Ok(())
    }

    /// R7: Observes a vote granted by `voter` in `term` for `candidate`.
    pub fn observe_vote(
        &mut self,
        voter: u64,
        term: u64,
        candidate: u64,
    ) -> Result<(), ObserverViolation> {
        if let Some(&first) = self.votes.get(&(voter, term))
            && first != candidate
        {
            return Err(ObserverViolation::DoubleVote {
                voter,
                term,
                first_candidate: first,
                second_candidate: candidate,
            });
        }
        self.votes.insert((voter, term), candidate);
        Ok(())
    }

    /// R8: Checks 1-based contiguous indexes, non-decreasing log terms, and `last_log_term <= current_term`.
    pub fn check_log_monotonicity(
        current_term: u64,
        log: &[LogEntry],
    ) -> Result<(), ObserverViolation> {
        let mut prev_term = 0u64;
        for (pos, entry) in log.iter().enumerate() {
            let expected_index = pos as u64 + 1;
            if entry.index != expected_index {
                return Err(ObserverViolation::LogMonotonicity {
                    detail: format!(
                        "expected 1-based index {expected_index}, got {}",
                        entry.index
                    ),
                });
            }
            if entry.term < prev_term {
                return Err(ObserverViolation::LogMonotonicity {
                    detail: format!(
                        "log term decreased at index {}: {} < {}",
                        entry.index, entry.term, prev_term
                    ),
                });
            }
            prev_term = entry.term;
        }
        if prev_term > current_term {
            return Err(ObserverViolation::LogMonotonicity {
                detail: format!("last_log_term {prev_term} exceeds current_term {current_term}"),
            });
        }
        Ok(())
    }

    /// R9: Observes `commit_index` and `log_len` within `(node_id, incarnation)`.
    pub fn observe_commit_index(
        &mut self,
        node_id: u64,
        incarnation: u64,
        commit_index: u64,
        log_len: u64,
    ) -> Result<(), ObserverViolation> {
        if log_len < commit_index {
            return Err(ObserverViolation::CommitMonotonicity {
                node_id,
                incarnation,
                detail: format!("log length {log_len} < commit_index {commit_index}"),
            });
        }
        let key = (node_id, incarnation);
        if let Some(&prev) = self.commit_indexes.get(&key)
            && commit_index < prev
        {
            return Err(ObserverViolation::CommitMonotonicity {
                node_id,
                incarnation,
                detail: format!("commit_index regressed from {prev} to {commit_index}"),
            });
        }
        self.commit_indexes.insert(key, commit_index);
        Ok(())
    }

    /// R10: Observes `last_applied` against `commit_index` within `(node_id, incarnation)`.
    pub fn observe_apply_progress(
        &mut self,
        node_id: u64,
        incarnation: u64,
        last_applied: u64,
        commit_index: u64,
    ) -> Result<(), ObserverViolation> {
        if last_applied > commit_index {
            return Err(ObserverViolation::ApplyOrder {
                node_id,
                incarnation,
                detail: format!("last_applied {last_applied} > commit_index {commit_index}"),
            });
        }
        let key = (node_id, incarnation);
        if let Some(&prev) = self.apply_progress.get(&key) {
            if last_applied < prev {
                return Err(ObserverViolation::ApplyOrder {
                    node_id,
                    incarnation,
                    detail: format!("last_applied regressed from {prev} to {last_applied}"),
                });
            }
            if last_applied > prev + 1 {
                return Err(ObserverViolation::ApplyOrder {
                    node_id,
                    incarnation,
                    detail: format!("last_applied skipped from {prev} to {last_applied}"),
                });
            }
        } else if last_applied > 1 {
            return Err(ObserverViolation::ApplyOrder {
                node_id,
                incarnation,
                detail: format!("initial last_applied skipped to {last_applied}"),
            });
        }
        self.apply_progress.insert(key, last_applied);
        Ok(())
    }

    /// R11: Records that `node_id` issued a persistence batch with `token`.
    pub fn observe_persist_batch(&mut self, node_id: u64, token: PersistToken) {
        self.synced_tokens.entry((node_id, token)).or_insert(false);
    }

    /// R11: Records that `node_id` completed synchronization for `token`.
    pub fn observe_persist_completed(&mut self, node_id: u64, token: PersistToken) {
        self.synced_tokens.insert((node_id, token), true);
    }

    /// R11: Verifies that any send or client reply depending on `token` occurs
    /// only after `PersistCompleted(token)` on `node_id`.
    pub fn observe_send_or_reply(
        &self,
        node_id: u64,
        depends_on: Option<PersistToken>,
    ) -> Result<(), ObserverViolation> {
        if let Some(token) = depends_on {
            let synced = self
                .synced_tokens
                .get(&(node_id, token))
                .copied()
                .unwrap_or(false);
            if !synced {
                return Err(ObserverViolation::PersistenceBeforeVisibility { node_id, token });
            }
        }
        Ok(())
    }

    /// A1–A8: Checks application, portfolio, order-book, and session invariants
    /// on `state` for `node_id` (plus `A7` on any `recent_fills`).
    pub fn observe_app_state(
        &mut self,
        node_id: u64,
        state: &AppState,
        recent_fills: &[Fill],
    ) -> Result<(), ObserverViolation> {
        let prev_sessions = self.last_sessions.get(&node_id);
        check_app_invariants(state, prev_sessions, recent_fills)?;

        let seq_map: BTreeMap<u64, u64> = state
            .sessions()
            .iter()
            .map(|(&client, row)| (client, row.sequence))
            .collect();
        self.last_sessions.insert(node_id, seq_map);
        Ok(())
    }
}

fn compare_digest_records(a: &DigestRecord, b: &DigestRecord) -> Result<(), ObserverViolation> {
    if a.term != b.term {
        return Err(ObserverViolation::TermMismatchAtIndex {
            index: a.index,
            node_a: a.node_id,
            term_a: a.term,
            node_b: b.node_id,
            term_b: b.term,
        });
    }
    if a.log_digest != b.log_digest {
        return Err(ObserverViolation::LogDigestMismatch {
            index: a.index,
            node_a: a.node_id,
            node_b: b.node_id,
        });
    }
    if a.state_digest != b.state_digest || a.component_digests != b.component_digests {
        return Err(ObserverViolation::StateDigestMismatch {
            index: a.index,
            node_a: a.node_id,
            node_b: b.node_id,
        });
    }
    Ok(())
}

/// Checks A1–A8 against an `AppState` snapshot, optional prior session sequences, and fills.
pub fn check_app_invariants(
    state: &AppState,
    prev_sessions: Option<&BTreeMap<u64, u64>>,
    recent_fills: &[Fill],
) -> Result<(), ObserverViolation> {
    if let Some(genesis) = state.genesis() {
        let genesis_cash: i128 = genesis.accounts.iter().map(|a| i128::from(a.cash)).sum();
        let genesis_pos: i128 = genesis
            .accounts
            .iter()
            .map(|a| i128::from(a.position))
            .sum();

        let mut total_cash: i128 = 0;
        let mut total_pos: i128 = 0;
        for (id, acct) in state.portfolio().accounts() {
            total_cash += i128::from(acct.cash);
            total_pos += i128::from(acct.position);

            if id == genesis.external_account {
                if acct.reserved_cash != 0 || acct.reserved_qty != 0 {
                    return Err(ObserverViolation::ApplicationInvariant {
                        invariant: "A3",
                        detail: format!(
                            "external account {id} has non-zero reservations ({}, {})",
                            acct.reserved_cash, acct.reserved_qty
                        ),
                    });
                }
            } else if acct.cash < 0
                || acct.position < 0
                || acct.reserved_cash < 0
                || acct.reserved_cash > acct.cash
                || acct.reserved_qty < 0
                || acct.reserved_qty > acct.position
            {
                return Err(ObserverViolation::ApplicationInvariant {
                    invariant: "A3",
                    detail: format!("client account {id} bounds violated: {acct:?}"),
                });
            }
        }

        if total_cash != genesis_cash {
            return Err(ObserverViolation::ApplicationInvariant {
                invariant: "A1",
                detail: format!("total cash {total_cash} != genesis {genesis_cash}"),
            });
        }
        if total_pos != genesis_pos {
            return Err(ObserverViolation::ApplicationInvariant {
                invariant: "A2",
                detail: format!("total position {total_pos} != genesis {genesis_pos}"),
            });
        }

        if let Some(book) = state.book() {
            let mut expected_reserved_cash: BTreeMap<u64, i128> = BTreeMap::new();
            let mut expected_reserved_qty: BTreeMap<u64, i128> = BTreeMap::new();
            let mut max_buy: Option<i64> = None;
            let mut min_sell: Option<i64> = None;

            for order in book.resting(Side::Buy) {
                if order.remaining <= 0
                    || !matches!(
                        order.status,
                        OrderStatus::Open | OrderStatus::PartiallyFilled
                    )
                {
                    return Err(ObserverViolation::ApplicationInvariant {
                        invariant: "A6",
                        detail: format!("invalid resting buy order {:?}", order.id),
                    });
                }
                max_buy = Some(max_buy.map_or(order.limit_px, |m| m.max(order.limit_px)));
                if order.account != genesis.external_account {
                    *expected_reserved_cash.entry(order.account).or_default() +=
                        i128::from(order.limit_px) * i128::from(order.remaining);
                }
            }

            for order in book.resting(Side::Sell) {
                if order.remaining <= 0
                    || !matches!(
                        order.status,
                        OrderStatus::Open | OrderStatus::PartiallyFilled
                    )
                {
                    return Err(ObserverViolation::ApplicationInvariant {
                        invariant: "A6",
                        detail: format!("invalid resting sell order {:?}", order.id),
                    });
                }
                min_sell = Some(min_sell.map_or(order.limit_px, |m| m.min(order.limit_px)));
                if order.account != genesis.external_account {
                    *expected_reserved_qty.entry(order.account).or_default() +=
                        i128::from(order.remaining);
                }
            }

            if let (Some(b), Some(s)) = (max_buy, min_sell)
                && b >= s
            {
                return Err(ObserverViolation::ApplicationInvariant {
                    invariant: "A6",
                    detail: format!("book crossed: max_buy {b} >= min_sell {s}"),
                });
            }

            for (id, acct) in state.portfolio().accounts() {
                if id == genesis.external_account {
                    continue;
                }
                let exp_cash = expected_reserved_cash.get(&id).copied().unwrap_or(0);
                let exp_qty = expected_reserved_qty.get(&id).copied().unwrap_or(0);
                if i128::from(acct.reserved_cash) != exp_cash {
                    return Err(ObserverViolation::ApplicationInvariant {
                        invariant: "A4",
                        detail: format!(
                            "account {id} reserved_cash {} != expected {exp_cash}",
                            acct.reserved_cash
                        ),
                    });
                }
                if i128::from(acct.reserved_qty) != exp_qty {
                    return Err(ObserverViolation::ApplicationInvariant {
                        invariant: "A4",
                        detail: format!(
                            "account {id} reserved_qty {} != expected {exp_qty}",
                            acct.reserved_qty
                        ),
                    });
                }
            }

            for order in book.orders() {
                if order.remaining < 0 || order.remaining > order.original {
                    return Err(ObserverViolation::ApplicationInvariant {
                        invariant: "A5",
                        detail: format!(
                            "order {:?} invalid remaining {} (orig {})",
                            order.id, order.remaining, order.original
                        ),
                    });
                }
            }

            if !recent_fills.is_empty() {
                let order_map: BTreeMap<(u64, u32), _> = book
                    .orders()
                    .map(|o| ((o.id.log_index, o.id.ordinal), o))
                    .collect();
                for fill in recent_fills {
                    if let (Some(buy), Some(sell)) = (
                        order_map.get(&(fill.buy_order.log_index, fill.buy_order.ordinal)),
                        order_map.get(&(fill.sell_order.log_index, fill.sell_order.ordinal)),
                    ) && (fill.px < sell.limit_px || fill.px > buy.limit_px)
                    {
                        return Err(ObserverViolation::ApplicationInvariant {
                            invariant: "A7",
                            detail: format!(
                                "fill px {} outside [{}, {}]",
                                fill.px, sell.limit_px, buy.limit_px
                            ),
                        });
                    }
                }
            }
        }
    }

    if let Some(prev) = prev_sessions {
        check_session_monotonicity(prev, state.sessions())?;
    }

    Ok(())
}

fn check_session_monotonicity(
    prev: &BTreeMap<u64, u64>,
    current: &Sessions,
) -> Result<(), ObserverViolation> {
    for (&client_id, &prev_seq) in prev {
        match current.get(&client_id) {
            Some(row) if row.sequence >= prev_seq => {}
            Some(row) => {
                return Err(ObserverViolation::ApplicationInvariant {
                    invariant: "A8",
                    detail: format!(
                        "client {client_id} session sequence regressed: {} < {prev_seq}",
                        row.sequence
                    ),
                });
            }
            None => {
                return Err(ObserverViolation::ApplicationInvariant {
                    invariant: "A8",
                    detail: format!("client {client_id} session entry disappeared"),
                });
            }
        }
    }
    Ok(())
}
