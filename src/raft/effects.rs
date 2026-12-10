//! Single-owner FIFO effect protocol, independent of drivers and storage.
//!
//! # Main Types
//!
//! - [`EffectCoordinator`] - Owns a [`RaftCore`] and serializes inputs into [`Effect`]s
//! - [`Ready`] - One transition's ordered effects
//! - [`Effect`] - One externally executable action
//! - [`ProtocolError`] - Explicit protocol violations

use std::collections::{BTreeMap, VecDeque};

use super::{
    core::{HardState, Input, LogEntry, RaftCore, State},
    rpc::Message,
};
use crate::common::Outcome;

/// Monotonic persistence identity, unique within an owner incarnation.
///
/// The "owner incarnation" is one [`EffectCoordinator`] instance: see
/// [`EffectCoordinator::new`] for how a fresh incarnation is created.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PersistToken(pub u64);

/// Synchronize hard state, then truncation, then append, before completing token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersistBatch {
    /// Identity echoed only after all required synchronization succeeds.
    pub token: PersistToken,
    /// Optional new term/vote.
    pub hard_state: Option<HardState>,
    /// Optional first index to remove.
    pub truncate_from: Option<u64>,
    /// Ordered appended entries.
    pub append: Vec<LogEntry>,
}

/// Pending proposal identity attached to an application delivery.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Proposal {
    /// Local reply handle.
    pub reply_to: u64,
    /// Leadership term in which the proposal was admitted.
    pub term: u64,
}

/// One committed entry and optional local client awaiting its outcome.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Apply {
    /// Entry delivered exactly once per incarnation.
    pub entry: LogEntry,
    /// Local proposal correlation, absent for replay and internal entries.
    pub proposal: Option<Proposal>,
}

/// Client result. Applied outcomes require matching completion evidence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    /// Request reached a nonleader.
    NotLeader,
    /// Leadership changed; client may retry its idempotency key.
    Retryable,
    /// Application result, correlated with log position and proposal term.
    Applied {
        /// Completed index.
        index: u64,
        /// Admission term.
        proposal_term: u64,
        /// Exact application-produced outcome.
        outcome: Outcome,
    },
}

/// Timer schedule expressed only in logical ticks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Timer {
    /// Reset election countdown.
    Election(u64),
    /// Reset heartbeat countdown.
    Heartbeat(u64),
}

/// One transition's ordered effects: persist, send, apply, respond, timers.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ready {
    /// Optional synchronization dependency for all effects in this batch.
    pub persist: Option<PersistBatch>,
    /// Outbound member/message pairs.
    pub send: Vec<(u64, Message)>,
    /// Contiguous committed entries, excluding previously queued deliveries.
    pub apply: Vec<Apply>,
    /// Client handle/result pairs.
    pub respond: Vec<(u64, Reply)>,
    /// Logical timer changes.
    pub timers: Vec<Timer>,
}

/// One externally executable action. Poll again only after recording this action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    /// Execute the complete ordered synchronization transaction.
    Persist(PersistBatch),
    /// Send a message to a member.
    Send(u64, Message),
    /// Deliver one committed entry to the application.
    Apply(Apply),
    /// Respond to a local client.
    Respond(u64, Reply),
    /// Update a logical timer.
    Timer(Timer),
}

/// Protocol violations are explicit and never release dependent actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ProtocolError {
    /// Token was absent, stale, duplicated, or for another operation.
    #[error("unexpected persistence token")]
    UnexpectedToken,
    /// Apply completion did not match the one outstanding delivery.
    #[error("unexpected application completion")]
    UnexpectedApplied,
    /// A core output violated the frozen contract; owner is stopped.
    #[error("invalid core Ready")]
    InvalidReady,
    /// Persistence failed; owner is permanently stopped.
    #[error("persistence failed")]
    PersistenceFailed,
    /// No further operation may execute after a fatal error.
    #[error("owner halted")]
    Halted,
}

/// Owns a pure core and serializes inputs/effects without callbacks or I/O.
///
/// [`next_effect`] removes one action from the front of the effect queue
/// before returning it. A synchronous completion may be submitted
/// immediately: its [`Ready`] is appended behind all older actions. While
/// persistence is pending, ordinary inputs queue. While apply is pending,
/// inputs can still change leadership, but a second [`Apply`] cannot escape.
/// Queues are in-memory; outer adapters must impose ingress backpressure.
///
/// [`next_effect`]: EffectCoordinator::next_effect
/// [`Ready`]: Ready
/// [`Apply`]: Apply
pub struct EffectCoordinator<C> {
    core: C,
    effects: VecDeque<Effect>,
    inputs: VecDeque<Input>,
    pending_token: Option<PersistToken>,
    highest_token: Option<PersistToken>,
    queued_index: u64,
    delivered: u64,
    applied: u64,
    inflight: Option<Apply>,
    completed: BTreeMap<u64, (Proposal, Outcome)>,
    halted: bool,
}

impl<C: RaftCore> EffectCoordinator<C> {
    /// Start a fresh incarnation at the empty application prefix.
    /// Durable recovery is supplied to the core by its constructor, not here.
    pub fn new(core: C) -> Self {
        Self {
            core,
            effects: VecDeque::new(),
            inputs: VecDeque::new(),
            pending_token: None,
            highest_token: None,
            queued_index: 0,
            delivered: 0,
            applied: 0,
            inflight: None,
            completed: BTreeMap::new(),
            halted: false,
        }
    }

    /// Immutable access prevents bypassing completion validation.
    pub fn core(&self) -> &C {
        &self.core
    }

    /// Current outstanding synchronization identity.
    pub fn pending_token(&self) -> Option<PersistToken> {
        self.pending_token
    }

    /// Highest index delivered to the application.
    pub fn delivered(&self) -> u64 {
        self.delivered
    }

    /// Highest index with a matching application completion.
    pub fn last_applied(&self) -> u64 {
        self.applied
    }

    /// Submit an input. Invalid completions do not mutate the owner or core.
    ///
    /// Dispatches by input kind: persistence completions must match the
    /// pending [`PersistToken`] and either clear it (on success) or halt the
    /// owner (on failure); application completions must match the single
    /// in-flight [`Apply`] and, when the proposal was admitted under the
    /// currently held leadership term, record the outcome in the completion
    /// evidence map for later [`Reply::Applied`] validation. All other inputs
    /// are queued in `inputs`. After dispatch, queued inputs are driven
    /// through the core until persistence or an invalid [`Ready`] blocks
    /// further progress.
    ///
    /// # Errors
    ///
    /// - [`Halted`] if the owner has already been permanently stopped
    /// - [`UnexpectedToken`] if a persistence completion arrives without a matching pending token
    /// - [`PersistenceFailed`] if persistence reported failure for the matching token; the owner is halted and its queues are cleared
    /// - [`UnexpectedApplied`] if an application completion arrives with no in-flight delivery or a mismatched index
    /// - [`InvalidReady`] if the core produces an invalid [`Ready`] after stepping
    ///
    /// [`Halted`]: ProtocolError::Halted
    /// [`UnexpectedToken`]: ProtocolError::UnexpectedToken
    /// [`PersistenceFailed`]: ProtocolError::PersistenceFailed
    /// [`UnexpectedApplied`]: ProtocolError::UnexpectedApplied
    /// [`InvalidReady`]: ProtocolError::InvalidReady
    pub fn submit(&mut self, input: Input) -> Result<(), ProtocolError> {
        if self.halted {
            return Err(ProtocolError::Halted);
        }
        match &input {
            Input::PersistCompleted(token) | Input::PersistFailed(token) => {
                if self.pending_token != Some(*token) {
                    return Err(ProtocolError::UnexpectedToken);
                }
                if matches!(input, Input::PersistFailed(_)) {
                    self.halted = true;
                    self.effects.clear();
                    self.inputs.clear();
                    return Err(ProtocolError::PersistenceFailed);
                }
                self.pending_token = None;
                let ready = self.core.step(input);
                self.enqueue(ready)?;
            }
            Input::Applied { index, outcome } => {
                let Some(delivery) = self.inflight.as_ref() else {
                    return Err(ProtocolError::UnexpectedApplied);
                };
                if delivery.entry.index != *index {
                    return Err(ProtocolError::UnexpectedApplied);
                }
                if let Some(proposal) = delivery.proposal.filter(|p| {
                    let status = self.core.status();
                    status.role == State::Leader && status.term == p.term
                }) {
                    self.completed.insert(*index, (proposal, outcome.clone()));
                }
                self.applied = *index;
                self.inflight = None;
                // Preserve input arrival order if another batch is being persisted.
                self.inputs.push_back(input);
            }
            _ => self.inputs.push_back(input),
        }
        self.drive_inputs()
    }

    /// Steps queued ordinary inputs until a persistence barrier appears.
    ///
    /// Drains [`Input`]s from the input queue only while no persistence
    /// token is pending and no [`Effect::Persist`] is still queued, then
    /// hands each resulting [`Ready`] to [`enqueue`].
    ///
    /// # Errors
    ///
    /// Propagates [`ProtocolError::Halted`] or [`ProtocolError::InvalidReady`]
    /// from [`enqueue`].
    ///
    /// [`Input`]: super::core::Input
    /// [`Effect::Persist`]: Effect::Persist
    /// [`Ready`]: Ready
    /// [`enqueue`]: EffectCoordinator::enqueue
    fn drive_inputs(&mut self) -> Result<(), ProtocolError> {
        // Do not step ordinary inputs ahead of a not-yet-issued persistence batch.
        while self.pending_token.is_none()
            && !self.effects.iter().any(|e| matches!(e, Effect::Persist(_)))
        {
            let Some(input) = self.inputs.pop_front() else {
                break;
            };
            let ready = self.core.step(input);
            self.enqueue(ready)?;
        }
        Ok(())
    }

    /// Validate a core transition and append its effects behind older ones.
    ///
    /// First discards completed proposal evidence that is no longer valid
    /// under the current leadership term. Then validates the persistence
    /// token (zero or non-monotonic tokens are rejected) and the apply
    /// indices (they must be contiguous starting after the previously
    /// queued index and must not exceed the committed index). On any
    /// validation failure the owner is halted and its queues are cleared.
    ///
    /// # Errors
    ///
    /// - [`Halted`] if the core reports a terminal failure
    /// - [`InvalidReady`] if the token or apply indices violate the contract
    ///
    /// [`Halted`]: ProtocolError::Halted
    /// [`InvalidReady`]: ProtocolError::InvalidReady
    fn enqueue(&mut self, ready: Ready) -> Result<(), ProtocolError> {
        if self.core.failed() {
            self.halted = true;
            self.effects.clear();
            self.inputs.clear();
            return Err(ProtocolError::Halted);
        }
        // Step-down invalidates abandoned reply evidence even if no reply follows.
        let status = self.core.status();
        self.completed.retain(|_, (proposal, _)| {
            status.role == State::Leader && proposal.term == status.term
        });
        let mut next = self.queued_index;
        let valid_token = ready
            .persist
            .as_ref()
            .is_none_or(|p| p.token.0 != 0 && self.highest_token.is_none_or(|old| p.token > old));
        let valid_apply = ready.apply.iter().all(|a| {
            let Some(expected) = next.checked_add(1) else {
                return false;
            };
            if a.entry.index != expected || a.entry.index > self.core.status().commit_index {
                return false;
            }
            next = expected;
            true
        });
        if !valid_token || !valid_apply {
            self.halted = true;
            self.effects.clear();
            self.inputs.clear();
            return Err(ProtocolError::InvalidReady);
        }
        self.queued_index = next;
        if let Some(persist) = ready.persist {
            self.highest_token = Some(persist.token);
            self.effects.push_back(Effect::Persist(persist));
        }
        self.effects.extend(
            ready
                .send
                .into_iter()
                .map(|(to, message)| Effect::Send(to, message)),
        );
        self.effects
            .extend(ready.apply.into_iter().map(Effect::Apply));
        self.effects.extend(
            ready
                .respond
                .into_iter()
                .map(|(to, reply)| Effect::Respond(to, reply)),
        );
        self.effects
            .extend(ready.timers.into_iter().map(Effect::Timer));
        Ok(())
    }

    /// Poll one eligible action. None means waiting for input or completion.
    ///
    /// A returned [`Effect::Persist`] is held as the pending token until its
    /// completion is submitted; a returned [`Effect::Apply`] is held as the
    /// one in-flight delivery until [`submit`] receives the matching
    /// [`Input::Applied`]. A [`Reply::Applied`] with mismatched completion
    /// evidence halts the owner; when the reply would no longer be valid
    /// under the current leadership it is downgraded to [`Reply::Retryable`].
    ///
    /// # Errors
    ///
    /// - [`Halted`] if the owner was permanently stopped
    /// - [`InvalidReady`] if drained inputs produce a contract violation or
    ///   an [`Reply::Applied`] carries mismatched completion evidence
    ///
    /// [`Halted`]: ProtocolError::Halted
    /// [`InvalidReady`]: ProtocolError::InvalidReady
    /// [`Effect::Persist`]: Effect::Persist
    /// [`Effect::Apply`]: Effect::Apply
    /// [`Reply::Applied`]: Reply::Applied
    /// [`Reply::Retryable`]: Reply::Retryable
    /// [`submit`]: EffectCoordinator::submit
    /// [`Input::Applied`]: super::core::Input::Applied
    pub fn next_effect(&mut self) -> Result<Option<Effect>, ProtocolError> {
        if self.halted {
            return Err(ProtocolError::Halted);
        }
        if self.pending_token.is_some() {
            return Ok(None);
        }
        self.drive_inputs()?;
        if matches!(self.effects.front(), Some(Effect::Apply(_))) && self.inflight.is_some() {
            return Ok(None);
        }
        let Some(mut effect) = self.effects.pop_front() else {
            return Ok(None);
        };
        match &mut effect {
            Effect::Persist(batch) => self.pending_token = Some(batch.token),
            Effect::Apply(delivery) => {
                self.delivered = delivery.entry.index;
                self.inflight = Some(delivery.clone());
            }
            Effect::Respond(
                to,
                Reply::Applied {
                    index,
                    proposal_term,
                    outcome,
                },
            ) => {
                let expected = (
                    Proposal {
                        reply_to: *to,
                        term: *proposal_term,
                    },
                    outcome.clone(),
                );
                let status = self.core.status();
                let eligible = status.role == State::Leader
                    && status.term == *proposal_term
                    && status.commit_term == Some(status.term);
                let evidence = self.completed.remove(index);
                if evidence.as_ref().is_some_and(|actual| actual != &expected)
                    || (eligible && evidence.as_ref() != Some(&expected))
                {
                    self.halted = true;
                    self.effects.clear();
                    return Err(ProtocolError::InvalidReady);
                }
                if !eligible {
                    effect = Effect::Respond(*to, Reply::Retryable);
                }
            }
            Effect::Respond(to, Reply::Retryable | Reply::NotLeader) => {
                self.completed
                    .retain(|_, (proposal, _)| proposal.reply_to != *to);
            }
            _ => {}
        }
        Ok(Some(effect))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::raft::{CoreStatus, EntryKind};

    struct LifecycleCore {
        status: CoreStatus,
        started: bool,
    }
    impl RaftCore for LifecycleCore {
        fn status(&self) -> CoreStatus {
            self.status
        }
        fn step(&mut self, input: Input) -> Ready {
            match input {
                Input::Tick if !self.started => {
                    self.started = true;
                    Ready {
                        apply: vec![Apply {
                            entry: LogEntry {
                                index: 1,
                                term: 3,
                                kind: EntryKind::Noop,
                            },
                            proposal: Some(Proposal {
                                reply_to: 55,
                                term: 3,
                            }),
                        }],
                        ..Ready::default()
                    }
                }
                Input::Tick => {
                    self.status.role = State::Follower;
                    self.status.term = 4;
                    Ready {
                        respond: vec![(55, Reply::Retryable)],
                        ..Ready::default()
                    }
                }
                Input::Applied { .. } => Ready::default(),
                _ => panic!("unexpected fixture input"),
            }
        }
    }

    #[test]
    fn step_down_reclaims_abandoned_outcomes_before_and_after_completion() {
        for complete_first in [true, false] {
            let core = LifecycleCore {
                status: CoreStatus {
                    role: State::Leader,
                    term: 3,
                    commit_index: 1,
                    commit_term: Some(3),
                },
                started: false,
            };
            let mut owner = EffectCoordinator::new(core);
            owner.submit(Input::Tick).unwrap();
            assert!(matches!(
                owner.next_effect().unwrap(),
                Some(Effect::Apply(_))
            ));
            let completion = Input::Applied {
                index: 1,
                outcome: Outcome::Success,
            };
            if complete_first {
                owner.submit(completion.clone()).unwrap();
                assert_eq!(owner.completed.len(), 1);
            }
            owner.submit(Input::Tick).unwrap();
            assert!(owner.completed.is_empty());
            assert_eq!(
                owner.next_effect().unwrap(),
                Some(Effect::Respond(55, Reply::Retryable))
            );
            if !complete_first {
                owner.submit(completion).unwrap();
            }
            assert!(owner.completed.is_empty());
            assert_eq!(owner.last_applied(), 1);
        }
    }
}
