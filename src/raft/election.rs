//! Election state machine for the fixed three-member cluster.
//!
//! Drive through [`EffectCoordinator`]: it serializes ordinary inputs while an
//! emitted persistence batch is pending. Replication, leader no-op and commit
//! belong to the following milestones and are not implemented here.
//!
//! # Main Types
//!
//! - [`ElectionCore`] - Follower/candidate/leader election over logical ticks
//! - [`ElectionError`] - Fail-stop election errors
//! - [`RecoveredElection`] - Recovered persistent metadata
use super::{
    CoreStatus, EffectCoordinator, HardState, Input, PersistBatch, PersistToken, RaftConfig,
    RaftCore, Ready, Reply, State, Timer,
    rpc::{Message, Rpc},
    timer::ElectionTimer,
};
use std::collections::BTreeSet;

/// Invalid initialization or exhausted monotonic protocol counters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ElectionError {
    /// Membership, timer bounds, vote or recovered log metadata is invalid.
    #[error("invalid election configuration or recovered state")]
    InvalidConfiguration,
    /// A term or persistence identity cannot advance without wrapping.
    #[error("election counter exhausted")]
    CounterExhausted,
    /// A caller bypassed the coordinator's persistence gate.
    #[error("unexpected transition while persistence is pending")]
    PersistencePending,
}

/// Recovered persistent metadata required by the election algorithm.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecoveredElection {
    /// Previously synchronized term and vote.
    pub hard_state: HardState,
    /// Last synchronized log index, zero for empty.
    pub last_log_index: u64,
    /// Last synchronized log term, zero for empty.
    pub last_log_term: u64,
}

/// Election-only implementation of the frozen pure Raft step interface.
#[derive(Debug)]
pub struct ElectionCore {
    node: u64,
    members: [u64; 3],
    hard: HardState,
    durable: HardState,
    last_index: u64,
    last_term: u64,
    role: State,
    leader_hint: Option<u64>,
    votes: BTreeSet<u64>,
    timer: ElectionTimer,
    token: u64,
    pending: Option<PersistToken>,
    failure: Option<ElectionError>,
}

impl ElectionCore {
    /// Constructs a follower from synchronized state and a fixed membership.
    ///
    /// # Arguments
    ///
    /// * `config` - Node identity and deterministic RNG seed
    /// * `members` - The three distinct member identities, including this node
    /// * `recovered` - Synchronized hard state and last log position
    /// * `min_timeout` - Inclusive lower bound for election timeouts in ticks
    /// * `max_timeout` - Inclusive upper bound for election timeouts in ticks
    ///
    /// The timeout range must be positive and inclusive, and the membership
    /// must contain `config.node_id`.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidConfiguration`] if membership, timer bounds, vote, or
    /// recovered log metadata are invalid.
    ///
    /// [`InvalidConfiguration`]: ElectionError::InvalidConfiguration
    pub fn new(
        config: RaftConfig,
        members: [u64; 3],
        recovered: RecoveredElection,
        min_timeout: u64,
        max_timeout: u64,
    ) -> Result<Self, ElectionError> {
        let unique: BTreeSet<_> = members.into_iter().collect();
        let hs = recovered.hard_state;
        if unique.len() != 3
            || !unique.contains(&config.node_id)
            || min_timeout == 0
            || min_timeout > max_timeout
            || hs.voted_for.is_some_and(|id| !unique.contains(&id))
            || (hs.current_term == 0 && hs.voted_for.is_some())
            || (recovered.last_log_index == 0) != (recovered.last_log_term == 0)
            || recovered.last_log_term > hs.current_term
        {
            return Err(ElectionError::InvalidConfiguration);
        }
        Ok(Self {
            node: config.node_id,
            members,
            hard: hs,
            durable: hs,
            last_index: recovered.last_log_index,
            last_term: recovered.last_log_term,
            role: State::Follower,
            leader_hint: None,
            votes: BTreeSet::new(),
            timer: ElectionTimer::new(config.rng_seed, min_timeout, max_timeout),
            token: 0,
            pending: None,
            failure: None,
        })
    }
    /// Wrap this core in its required single-owner persistence coordinator.
    pub fn into_coordinator(self) -> EffectCoordinator<Self> {
        EffectCoordinator::new(self)
    }
    /// Current in-memory persistent state (may await synchronization).
    pub fn hard_state(&self) -> HardState {
        self.hard
    }
    /// Last synchronized persistent state.
    pub fn durable_hard_state(&self) -> HardState {
        self.durable
    }
    /// Countdown in logical ticks; no election timer is active while leader.
    pub fn election_remaining(&self) -> Option<u64> {
        (self.role != State::Leader).then(|| self.timer.remaining())
    }
    /// Last observed valid leader, if any.
    pub fn leader_hint(&self) -> Option<u64> {
        self.leader_hint
    }
    /// Terminal failure, which causes all later transitions to produce no effects.
    pub fn failure(&self) -> Option<ElectionError> {
        self.failure
    }
    /// Number of distinct votes in the current election, including self.
    pub fn vote_count(&self) -> usize {
        self.votes.len()
    }
    /// Record the current hard state as the pending persistence batch.
    ///
    /// Allocates the next [`PersistToken`], stores it as the pending token,
    /// and writes a [`PersistBatch`] into `ready.persist`. Returns `true` on
    /// success, or records [`CounterExhausted`] and returns `false` when the
    /// token cannot be incremented.
    ///
    /// [`PersistToken`]: super::effects::PersistToken
    /// [`PersistBatch`]: super::effects::PersistBatch
    /// [`CounterExhausted`]: ElectionError::CounterExhausted
    pub(crate) fn persist(&mut self, ready: &mut Ready) -> bool {
        let Some(id) = self.token.checked_add(1) else {
            self.failure = Some(ElectionError::CounterExhausted);
            return false;
        };
        self.token = id;
        let token = PersistToken(id);
        self.pending = Some(token);
        ready.persist = Some(PersistBatch {
            token,
            hard_state: Some(self.hard),
            truncate_from: None,
            append: vec![],
        });
        true
    }
    /// Update the cached last log index and term after a local append.
    pub(crate) fn set_log_end(&mut self, index: u64, term: u64) {
        self.last_index = index;
        self.last_term = term;
    }
    /// Redraw the election countdown and emit the resulting timer effect.
    fn reset_timer(&mut self, ready: &mut Ready) {
        let ticks = self.timer.reset();
        ready.timers.push(Timer::Election(ticks));
    }
    /// Push an outgoing message from this node into the ready batch.
    ///
    /// # Arguments
    ///
    /// * `ready` - Transition accumulator receiving the send
    /// * `to` - Destination member id
    /// * `id` - Request id echoed in the message envelope
    /// * `rpc` - Typed RPC body
    fn send(&self, ready: &mut Ready, to: u64, id: u64, rpc: Rpc) {
        ready.send.push((
            to,
            Message {
                term: self.hard.current_term,
                from: self.node,
                request_id: id,
                rpc,
            },
        ));
    }
    /// Advance the logical clock, starting an election when the timer expires.
    ///
    /// Does nothing while leader or while the timer has not expired. On
    /// expiry, increments the term, votes for self, transitions to candidate,
    /// persists the new state, requests votes from every peer, and resets the
    /// timer. Records [`CounterExhausted`] if the term cannot be incremented.
    ///
    /// [`CounterExhausted`]: ElectionError::CounterExhausted
    fn tick(&mut self) -> Ready {
        let mut ready = Ready::default();
        if self.role == State::Leader || !self.timer.tick() {
            return ready;
        }
        let Some(term) = self.hard.current_term.checked_add(1) else {
            self.failure = Some(ElectionError::CounterExhausted);
            return ready;
        };
        self.hard = HardState {
            current_term: term,
            voted_for: Some(self.node),
        };
        self.role = State::Candidate;
        self.leader_hint = None;
        self.votes.clear();
        self.votes.insert(self.node);
        if !self.persist(&mut ready) {
            return Ready::default();
        }
        for peer in self.members {
            if peer != self.node {
                self.send(
                    &mut ready,
                    peer,
                    term,
                    Rpc::RequestVote {
                        last_log_index: self.last_index,
                        last_log_term: self.last_term,
                    },
                );
            }
        }
        self.reset_timer(&mut ready);
        ready
    }
    /// Handle a received RPC from a peer member.
    ///
    /// Rejects messages that are not addressed by the claimed sender, that
    /// originate from this node, or that come from outside the membership.
    /// A higher term forces a step-down and clears any recorded vote; the
    /// response then depends on the RPC variant (vote grant, vote tally,
    /// leader hint, or a bare step-down acknowledgement). Emits any
    /// resulting persistence, send, and timer effects.
    fn receive(&mut self, from: u64, message: Message) -> Ready {
        let mut ready = Ready::default();
        if from != message.from || from == self.node || !self.members.contains(&from) {
            return ready;
        }
        let higher = message.term > self.hard.current_term;
        if higher {
            self.hard = HardState {
                current_term: message.term,
                voted_for: None,
            };
            self.role = State::Follower;
            self.leader_hint = None;
            self.votes.clear();
        }
        match message.rpc {
            Rpc::RequestVote {
                last_log_index,
                last_log_term,
            } => {
                let granted = message.term == self.hard.current_term
                    && last_log_term <= message.term
                    && (last_log_index == 0) == (last_log_term == 0)
                    && (self.hard.voted_for.is_none() || self.hard.voted_for == Some(from))
                    && (last_log_term, last_log_index) >= (self.last_term, self.last_index);
                if granted {
                    self.hard.voted_for = Some(from);
                }
                if (higher || granted) && !self.persist(&mut ready) {
                    return Ready::default();
                }
                self.send(
                    &mut ready,
                    from,
                    message.request_id,
                    Rpc::VoteResponse {
                        request_id: message.request_id,
                        granted,
                    },
                );
                if granted {
                    self.reset_timer(&mut ready);
                }
            }
            Rpc::VoteResponse {
                request_id,
                granted,
            } => {
                if higher && !self.persist(&mut ready) {
                    return Ready::default();
                }
                if message.term == self.hard.current_term
                    && self.role == State::Candidate
                    && granted
                    && request_id == self.hard.current_term
                    && message.request_id == request_id
                {
                    self.votes.insert(from);
                    if self.votes.len() >= 2 {
                        self.role = State::Leader;
                        self.leader_hint = Some(self.node);
                    }
                }
            }
            Rpc::AppendEntries { .. } => {
                if higher && !self.persist(&mut ready) {
                    return Ready::default();
                }
                if message.term == self.hard.current_term {
                    self.role = State::Follower;
                    self.leader_hint = Some(from);
                    self.votes.clear();
                    self.reset_timer(&mut ready);
                }
                // Prefix validation and append responses are handled by log replication.
            }
            Rpc::AppendResponse { .. } => {
                if higher {
                    self.persist(&mut ready);
                }
            }
        }
        ready
    }
}

impl RaftCore for ElectionCore {
    fn step(&mut self, input: Input) -> Ready {
        if self.failure.is_some() {
            return Ready::default();
        }
        if let Some(token) = self.pending {
            return match input {
                Input::PersistCompleted(t) if t == token => {
                    self.pending = None;
                    self.durable = self.hard;
                    Ready::default()
                }
                _ => {
                    self.failure = Some(ElectionError::PersistencePending);
                    Ready::default()
                }
            };
        }
        match input {
            Input::Tick => self.tick(),
            Input::Receive { from, message } => self.receive(from, message),
            Input::Propose { reply_to, .. } => Ready {
                respond: vec![(
                    reply_to,
                    if self.role == State::Leader {
                        Reply::Retryable
                    } else {
                        Reply::NotLeader
                    },
                )],
                ..Ready::default()
            },
            Input::PersistCompleted(_) | Input::PersistFailed(_) => {
                self.failure = Some(ElectionError::PersistencePending);
                Ready::default()
            }
            Input::Applied { .. } => Ready::default(),
        }
    }
    fn status(&self) -> CoreStatus {
        CoreStatus {
            role: self.role,
            term: self.hard.current_term,
            commit_index: 0,
            commit_term: None,
        }
    }
}
