//! Pure log replication layered on the election state machine.
use super::{
    Apply, CoreStatus, EffectCoordinator, ElectionCore, ElectionError, EntryKind, HardState, Input,
    LogEntry, PersistToken, Proposal, RaftConfig, RaftCore, Ready, RecoveredElection, Reply, State,
    log::Log,
    rpc::{Correlation, Message, Rpc},
};
use crate::common::Outcome;
use std::collections::BTreeMap;

/// Fail-stop replication invariant or counter failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ReplicationError {
    /// Invalid recovered state or membership.
    #[error("invalid recovered replication state")]
    InvalidRecovery,
    /// An append attempted to overwrite a committed entry.
    #[error("conflict with committed prefix")]
    CommittedConflict,
    /// A protocol counter cannot be advanced.
    #[error("replication counter exhausted")]
    CounterExhausted,
}

/// Per-follower progress; one request is tracked at a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    /// Highest verified replicated index.
    pub match_index: u64,
    /// Next index to send.
    pub next_index: u64,
    /// Current request identity and exact range.
    pub inflight: Option<Correlation>,
}

/// Replication, commitment, leader no-op, and ordered application layered on election.
#[derive(Debug)]
pub struct ReplicationCore {
    election: ElectionCore,
    node: u64,
    members: [u64; 3],
    log: Log,
    committed: u64,
    self_synchronized_index: u64,
    pending_sync: Option<(PersistToken, u64)>,
    queued_apply: u64,
    last_applied: u64,
    pending_proposals: BTreeMap<u64, Proposal>,
    progress: BTreeMap<u64, Progress>,
    request_id: u64,
    failure: Option<ReplicationError>,
}

impl ReplicationCore {
    /// Recover a full synchronized log. `committed` is supplied by the caller;
    /// normally zero on restart, but may represent a validated live prefix.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidRecovery`] if the supplied entries are not contiguous
    /// with strictly increasing terms bounded by `hard.current_term`,
    /// `committed` exceeds the log's last index, or the embedded election
    /// configuration is rejected.
    ///
    /// [`InvalidRecovery`]: ReplicationError::InvalidRecovery
    pub fn new(
        config: RaftConfig,
        members: [u64; 3],
        hard: HardState,
        entries: Vec<LogEntry>,
        committed: u64,
        min_timeout: u64,
        max_timeout: u64,
    ) -> Result<Self, ReplicationError> {
        let log = Log::new(entries, hard.current_term).ok_or(ReplicationError::InvalidRecovery)?;
        if committed > log.last_index() {
            return Err(ReplicationError::InvalidRecovery);
        }
        let last = log.last_index();
        let election = ElectionCore::new(
            config,
            members,
            RecoveredElection {
                hard_state: hard,
                last_log_index: last,
                last_log_term: log.term(last).unwrap_or(0),
            },
            min_timeout,
            max_timeout,
        )
        .map_err(|_| ReplicationError::InvalidRecovery)?;
        Ok(Self {
            election,
            node: config.node_id,
            members,
            log,
            committed,
            self_synchronized_index: last,
            pending_sync: None,
            queued_apply: 0,
            last_applied: 0,
            pending_proposals: BTreeMap::new(),
            progress: BTreeMap::new(),
            request_id: 0,
            failure: None,
        })
    }
    /// Wrap in the single-owner coordinator required for persistence ordering.
    pub fn into_coordinator(self) -> EffectCoordinator<Self> {
        EffectCoordinator::new(self)
    }
    /// In-memory log; dependent effects wait for synchronization.
    pub fn log(&self) -> &Log {
        &self.log
    }
    /// Highest own log index known to be synchronized.
    pub fn self_synchronized_index(&self) -> u64 {
        self.self_synchronized_index
    }
    /// Highest log index with a completed application delivery.
    pub fn last_applied(&self) -> u64 {
        self.last_applied
    }
    /// Number of client proposals awaiting application and response.
    pub fn pending_proposals(&self) -> usize {
        self.pending_proposals.len()
    }
    /// Per-peer progress, if currently leader.
    pub fn progress(&self, peer: u64) -> Option<Progress> {
        self.progress.get(&peer).copied()
    }
    /// Fail-stop invariant violation.
    pub fn failure(&self) -> Option<ReplicationError> {
        self.failure
    }
    /// Election failure, if any.
    pub fn election_failure(&self) -> Option<ElectionError> {
        self.election.failure()
    }
    /// Queue the next append (or heartbeat) for `peer` into `ready.send`.
    ///
    /// Reuses the outstanding inflight correlation when one is already
    /// pending and only appends more entries; otherwise allocates a fresh
    /// request id. Records [`InvalidRecovery`] or [`CounterExhausted`] and
    /// returns without emitting a send if the correlation cannot be
    /// validated or the range cannot be computed.
    ///
    /// [`InvalidRecovery`]: ReplicationError::InvalidRecovery
    /// [`CounterExhausted`]: ReplicationError::CounterExhausted
    fn send_append(&mut self, peer: u64, ready: &mut Ready) {
        let Some(progress) = self.progress.get(&peer).copied() else {
            return;
        };
        let prev = progress
            .inflight
            .map_or(progress.next_index - 1, |c| c.prev_log_index);
        let Some(prev_term) = self.log.term(prev) else {
            self.failure = Some(ReplicationError::InvalidRecovery);
            return;
        };
        let Ok(offset) = usize::try_from(prev) else {
            self.failure = Some(ReplicationError::CounterExhausted);
            return;
        };
        let count = progress.inflight.map_or(64, |c| {
            usize::try_from(c.last_log_index - c.prev_log_index).unwrap_or(usize::MAX)
        });
        let entries: Vec<_> = self
            .log
            .entries
            .iter()
            .skip(offset)
            .take(count)
            .cloned()
            .collect();
        let Some(last) = prev.checked_add(entries.len() as u64) else {
            self.failure = Some(ReplicationError::CounterExhausted);
            return;
        };
        let correlation = if let Some(c) = progress.inflight {
            if c.last_log_index != last {
                self.failure = Some(ReplicationError::InvalidRecovery);
                return;
            }
            c
        } else {
            let Some(id) = self.request_id.checked_add(1) else {
                self.failure = Some(ReplicationError::CounterExhausted);
                return;
            };
            self.request_id = id;
            Correlation {
                request_id: id,
                prev_log_index: prev,
                last_log_index: last,
            }
        };
        if let Some(p) = self.progress.get_mut(&peer) {
            p.inflight = Some(correlation);
        }
        ready.send.push((
            peer,
            Message {
                term: self.election.hard_state().current_term,
                from: self.node,
                request_id: correlation.request_id,
                rpc: Rpc::AppendEntries {
                    correlation,
                    prev_log_term: prev_term,
                    entries,
                    leader_commit: self.committed,
                },
            },
        ));
    }
    /// Append the leadership no-op entry, persist it, and initialize peer progress.
    ///
    /// Records [`CounterExhausted`] if the next log index cannot be computed.
    ///
    /// [`CounterExhausted`]: ReplicationError::CounterExhausted
    fn become_leader(&mut self, ready: &mut Ready) {
        let Some(next) = self.log.last_index().checked_add(1) else {
            self.failure = Some(ReplicationError::CounterExhausted);
            return;
        };
        let term = self.election.hard_state().current_term;
        let noop = LogEntry {
            index: next,
            term,
            kind: EntryKind::Noop,
        };
        if ready.persist.is_none() && !self.election.persist(ready) {
            return;
        }
        self.log.entries.push(noop.clone());
        if let Some(persist) = &mut ready.persist {
            persist.append.push(noop);
        }
        self.election.set_log_end(next, term);
        self.progress.clear();
        for peer in self.members {
            if peer != self.node {
                self.progress.insert(
                    peer,
                    Progress {
                        match_index: 0,
                        next_index: next,
                        inflight: None,
                    },
                );
                self.send_append(peer, ready);
            }
        }
    }
    /// Handle an incoming [`Rpc::AppendEntries`] from the leader.
    ///
    /// Validates the transmitted range, truncates any conflicting
    /// uncommitted suffix, extends the local log with the new entries, and
    /// applies the leader's committed index. Always pushes an
    /// [`Rpc::AppendResponse`] into `ready.send`. Records [`CommittedConflict`]
    /// if a received entry would overwrite a committed one.
    ///
    /// [`Rpc::AppendEntries`]: super::rpc::Rpc::AppendEntries
    /// [`Rpc::AppendResponse`]: super::rpc::Rpc::AppendResponse
    /// [`CommittedConflict`]: ReplicationError::CommittedConflict
    fn append_request(&mut self, from: u64, message: &Message, ready: &mut Ready) {
        let Rpc::AppendEntries {
            correlation,
            prev_log_term,
            entries,
            leader_commit,
        } = &message.rpc
        else {
            return;
        };
        let c = *correlation;
        let last = self.log.last_index();
        let valid_range = c.request_id == message.request_id
            && c.prev_log_index.checked_add(entries.len() as u64) == Some(c.last_log_index)
            && entries.iter().enumerate().all(|(i, e)| {
                c.prev_log_index.checked_add(i as u64 + 1) == Some(e.index)
                    && e.term > 0
                    && e.term <= message.term
                    && (e.term >= *prev_log_term)
            })
            && entries.windows(2).all(|w| w[0].term <= w[1].term);
        let mut success = false;
        if message.term == self.election.hard_state().current_term
            && valid_range
            && self.log.term(c.prev_log_index) == Some(*prev_log_term)
        {
            let mut truncate = None;
            let mut append_start = entries.len();
            for (i, entry) in entries.iter().enumerate() {
                match self.log.term(entry.index) {
                    Some(term) if term == entry.term => {}
                    Some(_) => {
                        if entry.index <= self.committed {
                            self.failure = Some(ReplicationError::CommittedConflict);
                            return;
                        }
                        truncate = Some(entry.index);
                        append_start = i;
                        break;
                    }
                    None => {
                        append_start = i;
                        break;
                    }
                }
            }
            if append_start < entries.len() {
                if ready.persist.is_none() && !self.election.persist(ready) {
                    return;
                }
                let suffix = entries[append_start..].to_vec();
                if let Some(start) = truncate {
                    let Ok(offset) = usize::try_from(start - 1) else {
                        self.failure = Some(ReplicationError::CounterExhausted);
                        return;
                    };
                    self.log.entries.truncate(offset);
                    self.self_synchronized_index = self.self_synchronized_index.min(start - 1);
                }
                self.log.entries.extend(suffix.iter().cloned());
                if let Some(persist) = &mut ready.persist {
                    persist.truncate_from = truncate;
                    persist.append = suffix;
                }
                let end = self.log.last_index();
                self.election
                    .set_log_end(end, self.log.term(end).unwrap_or(0));
            }
            if *leader_commit > self.committed {
                let next_commit = (*leader_commit).min(c.last_log_index);
                if next_commit > self.committed {
                    self.committed = next_commit;
                }
            }
            success = true;
        }
        ready.send.push((
            from,
            Message {
                term: self.election.hard_state().current_term,
                from: self.node,
                request_id: message.request_id,
                rpc: Rpc::AppendResponse {
                    correlation: c,
                    success,
                    match_index: if success { c.last_log_index } else { 0 },
                    last_log_index: if success { self.log.last_index() } else { last },
                },
            },
        ));
    }
    /// Process a follower's response to an outgoing append.
    ///
    /// Ignores responses that do not match the current leader term, do not
    /// echo the in-flight correlation, or (on success) report a mismatched
    /// match index. Updates the peer's progress and dispatches the next
    /// append when the peer still lags the leader's log. Records
    /// [`CounterExhausted`] if progress counters cannot be advanced.
    ///
    /// [`CounterExhausted`]: ReplicationError::CounterExhausted
    fn append_response(&mut self, from: u64, message: &Message, ready: &mut Ready) {
        let Rpc::AppendResponse {
            correlation,
            success,
            match_index,
            last_log_index,
        } = &message.rpc
        else {
            return;
        };
        if self.election.status().role != State::Leader
            || message.term != self.election.hard_state().current_term
            || message.request_id != correlation.request_id
        {
            return;
        }
        let Some(p) = self.progress.get_mut(&from) else {
            return;
        };
        if p.inflight != Some(*correlation) {
            return;
        }
        if *success && *match_index != correlation.last_log_index {
            return;
        }
        p.inflight = None;
        if *success {
            p.match_index = p.match_index.max(*match_index);
            let Some(next) = p.match_index.checked_add(1) else {
                self.failure = Some(ReplicationError::CounterExhausted);
                return;
            };
            p.next_index = p.next_index.max(next);
        } else {
            let Some(floor) = p.match_index.checked_add(1) else {
                self.failure = Some(ReplicationError::CounterExhausted);
                return;
            };
            p.next_index = floor.max(
                p.next_index
                    .saturating_sub(1)
                    .min(last_log_index.saturating_add(1)),
            );
        }
        if p.next_index <= self.log.last_index() {
            self.send_append(from, ready);
        }
    }
    /// Append a client proposal to the leader log and replicate it.
    ///
    /// The new entry is persisted, cached as a pending proposal, and an
    /// append is dispatched to every peer with no inflight request. Records
    /// [`CounterExhausted`] if the next log index cannot be computed.
    ///
    /// [`CounterExhausted`]: ReplicationError::CounterExhausted
    fn propose(&mut self, bytes: Vec<u8>, reply_to: u64, ready: &mut Ready) {
        let Some(index) = self.log.last_index().checked_add(1) else {
            self.failure = Some(ReplicationError::CounterExhausted);
            return;
        };
        let term = self.election.hard_state().current_term;
        let entry = LogEntry {
            index,
            term,
            kind: EntryKind::Command(bytes),
        };
        if ready.persist.is_none() && !self.election.persist(ready) {
            return;
        }
        self.log.entries.push(entry.clone());
        if let Some(persist) = &mut ready.persist {
            persist.append.push(entry);
        }
        self.election.set_log_end(index, term);
        self.pending_proposals
            .insert(index, Proposal { reply_to, term });
        for peer in self.members {
            if peer != self.node
                && self
                    .progress
                    .get(&peer)
                    .is_some_and(|p| p.inflight.is_none())
            {
                self.send_append(peer, ready);
            }
        }
    }
    /// Acknowledge an application delivery, replying to the original client.
    ///
    /// Updates [`last_applied`] and, when this index was a local proposal,
    /// emits a [`Reply::Applied`] if the proposal's term is still the leader
    /// term and the entry is committed at that term; otherwise emits
    /// [`Reply::Retryable`].
    ///
    /// [`last_applied`]: ReplicationCore::last_applied
    /// [`Reply::Applied`]: super::effects::Reply::Applied
    /// [`Reply::Retryable`]: super::effects::Reply::Retryable
    fn applied(&mut self, index: u64, outcome: Outcome, ready: &mut Ready) {
        self.last_applied = self.last_applied.max(index);
        if let Some(proposal) = self.pending_proposals.remove(&index) {
            let status = self.election.status();
            if status.role == State::Leader
                && status.term == proposal.term
                && self.log.term(index) == Some(proposal.term)
                && self.committed >= index
            {
                ready.respond.push((
                    proposal.reply_to,
                    Reply::Applied {
                        index,
                        proposal_term: proposal.term,
                        outcome,
                    },
                ));
            } else {
                ready.respond.push((proposal.reply_to, Reply::Retryable));
            }
        }
    }
    /// Advance the committed index to the highest term-matching majority index.
    ///
    /// Scans indices from the largest candidate (minimum of own
    /// synchronization index, own log end, and the best peer match) down to
    /// `committed + 1`, committing the first one whose term equals the
    /// current leader term. Does nothing when not leader or when the current
    /// term has not yet been replicated on a majority.
    fn advance_commit(&mut self) {
        let term = self.election.hard_state().current_term;
        let max_peer_match = self
            .progress
            .values()
            .map(|p| p.match_index)
            .max()
            .unwrap_or(0);
        let upper = self
            .self_synchronized_index
            .min(self.log.last_index())
            .min(max_peer_match);
        for n in (self.committed + 1..=upper).rev() {
            if self.log.term(n) == Some(term) {
                self.committed = n;
                break;
            }
        }
    }
    /// Queue application deliveries for entries committed since the last drain.
    ///
    /// Emits one [`Apply`] per index in `(queued_apply, committed]`, attaching
    /// the tracked [`Proposal`] only while the current term is still leader
    /// and matches the proposal's admission term. Records
    /// [`CounterExhausted`] or [`InvalidRecovery`] if the entry offsets
    /// cannot be located.
    ///
    /// [`Apply`]: super::effects::Apply
    /// [`Proposal`]: super::effects::Proposal
    /// [`CounterExhausted`]: ReplicationError::CounterExhausted
    /// [`InvalidRecovery`]: ReplicationError::InvalidRecovery
    fn emit_apply(&mut self, ready: &mut Ready) {
        let role = self.election.status().role;
        let term = self.election.hard_state().current_term;
        while self.queued_apply < self.committed {
            let Some(next) = self.queued_apply.checked_add(1) else {
                self.failure = Some(ReplicationError::CounterExhausted);
                return;
            };
            let Some(offset) = next.checked_sub(1).and_then(|v| usize::try_from(v).ok()) else {
                self.failure = Some(ReplicationError::CounterExhausted);
                return;
            };
            let Some(entry) = self.log.entries.get(offset).cloned() else {
                self.failure = Some(ReplicationError::InvalidRecovery);
                return;
            };
            let proposal = self
                .pending_proposals
                .get(&next)
                .copied()
                .filter(|p| role == State::Leader && term == p.term);
            ready.apply.push(Apply { entry, proposal });
            self.queued_apply = next;
        }
    }
}

impl RaftCore for ReplicationCore {
    fn step(&mut self, input: Input) -> Ready {
        if self.failure.is_some() || self.election.failure().is_some() {
            return Ready::default();
        }
        let before = self.election.status().role;
        let is_tick = matches!(input, Input::Tick);
        let propose = match &input {
            Input::Propose { bytes, reply_to } => Some((bytes.clone(), *reply_to)),
            _ => None,
        };
        let persist_completed = match &input {
            Input::PersistCompleted(token) => Some(*token),
            _ => None,
        };
        let applied = match &input {
            Input::Applied { index, outcome } => Some((*index, outcome.clone())),
            _ => None,
        };
        let msg = match &input {
            Input::Receive { from, message }
                if *from == message.from && *from != self.node && self.members.contains(from) =>
            {
                Some((*from, message.clone()))
            }
            _ => None,
        };
        let mut ready = self.election.step(input);
        if self.election.failure().is_some() {
            return Ready::default();
        }
        let role = self.election.status().role;
        if let Some(token) = persist_completed
            && let Some((expected, synced_idx)) = self.pending_sync.take()
            && expected == token
        {
            self.self_synchronized_index = self.self_synchronized_index.max(synced_idx);
        }
        if role != State::Leader {
            self.progress.clear();
            for (_, proposal) in std::mem::take(&mut self.pending_proposals) {
                ready.respond.push((proposal.reply_to, Reply::Retryable));
            }
        }
        if before != State::Leader && role == State::Leader {
            self.become_leader(&mut ready);
        }
        if before == State::Leader && role == State::Leader && is_tick {
            for peer in self.members {
                if peer != self.node {
                    self.send_append(peer, &mut ready);
                }
            }
        }
        if let Some((from, message)) = msg {
            match message.rpc {
                Rpc::AppendEntries { .. } => self.append_request(from, &message, &mut ready),
                Rpc::AppendResponse { .. } => self.append_response(from, &message, &mut ready),
                _ => {}
            }
        }
        if let Some((bytes, reply_to)) = propose
            && role == State::Leader
        {
            ready.respond.clear();
            self.propose(bytes, reply_to, &mut ready);
        }
        if let Some((index, outcome)) = applied {
            self.applied(index, outcome, &mut ready);
        }
        if role == State::Leader {
            self.advance_commit();
        }
        if self.committed > self.queued_apply {
            self.emit_apply(&mut ready);
        }
        if let Some(persist) = &ready.persist {
            self.pending_sync = Some((persist.token, self.log.last_index()));
        }
        if self.failure.is_some() {
            Ready::default()
        } else {
            ready
        }
    }
    fn status(&self) -> CoreStatus {
        CoreStatus {
            commit_index: self.committed,
            commit_term: (self.committed > 0)
                .then(|| self.log.term(self.committed))
                .flatten(),
            ..self.election.status()
        }
    }
    fn failed(&self) -> bool {
        self.failure.is_some() || self.election.failure().is_some()
    }
}
