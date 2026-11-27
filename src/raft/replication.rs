//! Pure log replication layered on the election state machine.
use super::{
    CoreStatus, EffectCoordinator, ElectionCore, ElectionError, HardState, Input, LogEntry,
    RaftConfig, RaftCore, Ready, RecoveredElection, State,
    log::Log,
    rpc::{Correlation, Message, Rpc},
};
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

/// Replication and election share one term, role, log and persistence owner.
/// Commitment advancement and the leader Noop belong to m03-t03.
#[derive(Debug)]
pub struct ReplicationCore {
    election: ElectionCore,
    node: u64,
    members: [u64; 3],
    log: Log,
    committed: u64,
    progress: BTreeMap<u64, Progress>,
    request_id: u64,
    failure: Option<ReplicationError>,
}

impl ReplicationCore {
    /// Recover a full synchronized log. `committed` is supplied by the caller;
    /// normally zero on restart, but may represent a validated live prefix.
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
    fn become_leader(&mut self, ready: &mut Ready) {
        let Some(next) = self.log.last_index().checked_add(1) else {
            self.failure = Some(ReplicationError::CounterExhausted);
            return;
        };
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
    fn append_request(&mut self, from: u64, message: &Message, ready: &mut Ready) {
        let Rpc::AppendEntries {
            correlation,
            prev_log_term,
            entries,
            ..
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
}

impl RaftCore for ReplicationCore {
    fn step(&mut self, input: Input) -> Ready {
        if self.failure.is_some() || self.election.failure().is_some() {
            return Ready::default();
        }
        let before = self.election.status().role;
        let is_tick = matches!(input, Input::Tick);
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
        if role != State::Leader {
            self.progress.clear();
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
        if self.failure.is_some() {
            Ready::default()
        } else {
            ready
        }
    }
    fn status(&self) -> CoreStatus {
        CoreStatus {
            commit_index: self.committed,
            ..self.election.status()
        }
    }
    fn failed(&self) -> bool {
        self.failure.is_some() || self.election.failure().is_some()
    }
}
