//! Single-owner Raft node runtime loop, failpoints, and inspection (`m06-t01`).

pub mod digest_history;

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use thiserror::Error;
use tokio::sync::{mpsc, oneshot, watch};
use tokio::task::JoinHandle;

use crate::common::{CommandError, DigestRecord, Outcome};
use crate::execution::{
    command::Request,
    digest::{LogKind, log_prefix_digest, state_digests},
    state::AppState,
    validation::ApplyError,
};
use crate::raft::{
    Effect, EffectCoordinator, EntryKind, Input, ProtocolError, RaftCore, ReplicationCore, Reply,
    State,
    rpc::{Message, Rpc},
};
use crate::storage::{PersistencePort, StorageError, drive_persist_batch};
use crate::transport::{OutboundTransport, PeerTransport, TransportError};

use digest_history::{DigestHistorySummary, DigestSink, DigestSinkError, NodeStatus};

const COMPONENT_NAMES: [&str; 6] = ["book", "orders", "fills", "accounts", "sessions", "market"];

/// Named runtime failpoints for deterministic crash-boundary testing (`m06-t01`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RuntimeFailpoint {
    /// Fires right before persisting a batch that appends log entries.
    BeforeAppend,
    /// Fires right after `PersistCompleted` when leader durability advances `commit_index`.
    AfterDurableMajority,
    /// Fires right after `commit_index` advances, before `Effect::Apply`.
    AfterCommit,
    /// Fires right after `AppState::apply` + `DigestSink::record` + `Input::Applied`,
    /// before delivering `Effect::Respond` to the awaiting client.
    AfterApplyBeforeReply,
}

/// Set of armed [`RuntimeFailpoint`] hooks on a [`NodeOwner`].
#[derive(Debug, Default, Clone)]
pub struct RuntimeFailpoints {
    armed: BTreeSet<RuntimeFailpoint>,
}

impl RuntimeFailpoints {
    /// Creates an empty failpoint set.
    pub fn new() -> Self {
        Self::default()
    }

    /// Arms a failpoint so the node halts cleanly when that boundary is reached.
    pub fn arm(&mut self, failpoint: RuntimeFailpoint) {
        self.armed.insert(failpoint);
    }

    /// Disarms a previously armed failpoint.
    pub fn disarm(&mut self, failpoint: RuntimeFailpoint) {
        self.armed.remove(&failpoint);
    }

    /// Checks and consumes an armed failpoint.
    fn take(&mut self, failpoint: RuntimeFailpoint) -> bool {
        self.armed.remove(&failpoint)
    }
}

/// Observability counters for a [`NodeOwner`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NodeMetrics {
    /// Total `Effect::Persist` batches completed.
    pub persist_batches: u64,
    /// Total `Effect::Send` messages emitted.
    pub messages_sent: u64,
    /// Total `Effect::Apply` entries completed.
    pub entries_applied: u64,
    /// Total `Effect::Respond` replies delivered.
    pub client_replies: u64,
    /// Inbound `AppendResponse` / `VoteResponse` messages ignored as stale or mismatched.
    pub stale_responses_ignored: u64,
    /// Inbound messages rejected due to `msg.from != authenticated_peer`.
    pub peer_mismatches_rejected: u64,
}

/// Configuration for [`NodeOwner`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeOwnerConfig {
    /// Local node ID.
    pub node_id: u64,
    /// Incarnation counter for this process/owner instance.
    pub incarnation: u64,
    /// Fixed 3-node cluster membership.
    pub members: [u64; 3],
}

/// Typed errors surfaced by [`NodeOwner`] and [`NodeRuntime`].
#[derive(Debug, Error)]
pub enum NodeError {
    /// Effect coordinator protocol error (halted or invalid transition).
    #[error("effect coordinator error: {0}")]
    Protocol(#[from] ProtocolError),

    /// Storage persistence failure (fail-stop).
    #[error("storage error: {0}")]
    Storage(#[from] StorageError),

    /// Digest sink failure (missing index, overflow in evidence mode, or I/O).
    #[error("digest sink error: {0}")]
    DigestSink(#[from] DigestSinkError),

    /// Canonical digest computation error.
    #[error("digest computation error: {0}")]
    Digest(String),

    /// Transport error during outbound send.
    #[error("transport error: {0}")]
    Transport(#[from] TransportError),

    /// Armed runtime failpoint triggered; owner halted at exact boundary.
    #[error("runtime failpoint triggered: {0:?}")]
    FailpointTriggered(RuntimeFailpoint),

    /// Owner was already halted by an earlier fatal error or failpoint.
    #[error("node owner is halted")]
    Halted,
}

/// Single logical owner serializing `EffectCoordinator<ReplicationCore>`,
/// `PersistencePort`, `AppState`, `DigestSink`, and client reply correlation.
pub struct NodeOwner<P: PersistencePort> {
    config: NodeOwnerConfig,
    coordinator: EffectCoordinator<ReplicationCore>,
    storage: P,
    app: AppState,
    log_digest: [u8; 32],
    digest_sink: DigestSink,
    leader_hint: Option<u64>,
    last_commit_index: u64,
    next_reply_id: u64,
    pending_replies: BTreeMap<u64, oneshot::Sender<Reply>>,
    completed_replies: BTreeMap<u64, Reply>,
    failpoints: RuntimeFailpoints,
    metrics: NodeMetrics,
    halted: bool,
}

impl<P: PersistencePort> NodeOwner<P> {
    /// Constructs a new [`NodeOwner`] from its core coordinator, storage, and digest sink.
    pub fn new(
        config: NodeOwnerConfig,
        coordinator: EffectCoordinator<ReplicationCore>,
        storage: P,
        digest_sink: DigestSink,
    ) -> Self {
        let initial_commit = coordinator.core().status().commit_index;
        Self {
            config,
            coordinator,
            storage,
            app: AppState::new(),
            log_digest: [0u8; 32],
            digest_sink,
            leader_hint: None,
            last_commit_index: initial_commit,
            next_reply_id: 1,
            pending_replies: BTreeMap::new(),
            completed_replies: BTreeMap::new(),
            failpoints: RuntimeFailpoints::new(),
            metrics: NodeMetrics::default(),
            halted: false,
        }
    }

    /// Returns whether the owner has halted due to a fatal error or failpoint.
    pub fn is_halted(&self) -> bool {
        self.halted
    }

    /// Mutable access to armed runtime failpoints.
    pub fn failpoints_mut(&mut self) -> &mut RuntimeFailpoints {
        &mut self.failpoints
    }

    /// Read-only access to the underlying `ReplicationCore`.
    pub fn core(&self) -> &ReplicationCore {
        self.coordinator.core()
    }

    /// Read-only access to the underlying `AppState`.
    pub fn app_state(&self) -> &AppState {
        &self.app
    }

    /// Read-only access to the persistence adapter.
    pub fn storage(&self) -> &P {
        &self.storage
    }

    /// Returns current observability metrics.
    pub fn metrics(&self) -> NodeMetrics {
        self.metrics
    }

    /// Returns any reply captured for `reply_to` (for synchronous tests without channels).
    pub fn take_completed_reply(&mut self, reply_to: u64) -> Option<Reply> {
        self.completed_replies.remove(&reply_to)
    }

    /// Submits a client proposal and returns `(reply_to, receiver)`.
    pub fn propose(
        &mut self,
        bytes: Vec<u8>,
    ) -> Result<(u64, oneshot::Receiver<Reply>), NodeError> {
        if self.halted {
            return Err(NodeError::Halted);
        }
        let reply_to = self.next_reply_id;
        self.next_reply_id = self.next_reply_id.saturating_add(1);
        let (tx, rx) = oneshot::channel();
        self.pending_replies.insert(reply_to, tx);
        self.submit_input(Input::Propose { bytes, reply_to })?;
        Ok((reply_to, rx))
    }

    /// Submits a raw [`Input`] to the coordinator, validating peer identity and
    /// tracking stale RPC responses.
    pub fn submit_input(&mut self, input: Input) -> Result<(), NodeError> {
        if self.halted {
            return Err(NodeError::Halted);
        }
        if let Input::Receive { from, message } = &input {
            if message.from != *from {
                self.metrics.peer_mismatches_rejected += 1;
                log::warn!(
                    "node-{} rejected peer mismatch: expected from={}, got from={}",
                    self.config.node_id,
                    from,
                    message.from
                );
                return Ok(());
            }
            let status = self.coordinator.core().status();
            match &message.rpc {
                Rpc::AppendEntries { .. } if message.term >= status.term => {
                    self.leader_hint = Some(*from);
                }
                Rpc::AppendResponse { correlation, .. } => {
                    let is_expected = status.role == State::Leader
                        && message.term == status.term
                        && self
                            .coordinator
                            .core()
                            .progress(*from)
                            .is_some_and(|p| p.inflight == Some(*correlation));
                    if !is_expected {
                        self.metrics.stale_responses_ignored += 1;
                    }
                }
                Rpc::VoteResponse { .. } => {
                    let is_expected =
                        status.role == State::Candidate && message.term == status.term;
                    if !is_expected {
                        self.metrics.stale_responses_ignored += 1;
                    }
                }
                _ => {}
            }
        }

        let prev_status = self.coordinator.core().status();
        if let Err(err) = self.coordinator.submit(input) {
            self.halted = true;
            return Err(NodeError::Protocol(err));
        }
        let status = self.coordinator.core().status();
        if status.role != prev_status.role || status.term != prev_status.term {
            log::info!(
                "node-{} state transition: {:?} (term {}) -> {:?} (term {})",
                self.config.node_id,
                prev_status.role,
                prev_status.term,
                status.role,
                status.term
            );
        }
        if status.role == State::Leader {
            self.leader_hint = Some(self.config.node_id);
        }
        Ok(())
    }

    /// Drains all currently eligible effects in strict `raft-design.md` §9.2 order:
    /// `Persist` -> `PersistCompleted` -> `Send` -> `Apply` (+ `DigestSink::record`) -> `Respond`.
    pub fn drain_effects<F>(&mut self, mut send_fn: F) -> Result<usize, NodeError>
    where
        F: FnMut(u64, Message) -> Result<(), TransportError>,
    {
        if self.halted {
            return Err(NodeError::Halted);
        }
        let mut processed = 0usize;
        loop {
            let next = match self.coordinator.next_effect() {
                Ok(Some(effect)) => effect,
                Ok(None) => break,
                Err(err) => {
                    self.halted = true;
                    return Err(NodeError::Protocol(err));
                }
            };
            processed += 1;

            match next {
                Effect::Persist(batch) => {
                    if !batch.append.is_empty()
                        && self.failpoints.take(RuntimeFailpoint::BeforeAppend)
                    {
                        self.halted = true;
                        return Err(NodeError::FailpointTriggered(
                            RuntimeFailpoint::BeforeAppend,
                        ));
                    }
                    let prev_commit = self.coordinator.core().status().commit_index;
                    match drive_persist_batch(&mut self.coordinator, &mut self.storage, &batch) {
                        Ok(Ok(())) => {
                            self.metrics.persist_batches += 1;
                            let new_status = self.coordinator.core().status();
                            if new_status.commit_index > prev_commit {
                                self.last_commit_index = new_status.commit_index;
                                log::info!(
                                    "node-{} commit_index advanced: {} -> {} (term {})",
                                    self.config.node_id,
                                    prev_commit,
                                    new_status.commit_index,
                                    new_status.term
                                );
                                if new_status.role == State::Leader
                                    && self.failpoints.take(RuntimeFailpoint::AfterDurableMajority)
                                {
                                    self.halted = true;
                                    log::warn!(
                                        "node-{} failpoint triggered: AfterDurableMajority",
                                        self.config.node_id
                                    );
                                    return Err(NodeError::FailpointTriggered(
                                        RuntimeFailpoint::AfterDurableMajority,
                                    ));
                                }
                                if self.failpoints.take(RuntimeFailpoint::AfterCommit) {
                                    self.halted = true;
                                    log::warn!(
                                        "node-{} failpoint triggered: AfterCommit",
                                        self.config.node_id
                                    );
                                    return Err(NodeError::FailpointTriggered(
                                        RuntimeFailpoint::AfterCommit,
                                    ));
                                }
                            }
                        }
                        Ok(Err(storage_err)) => {
                            self.halted = true;
                            return Err(NodeError::Storage(storage_err));
                        }
                        Err(proto_err) => {
                            self.halted = true;
                            return Err(NodeError::Protocol(proto_err));
                        }
                    }
                }
                Effect::Send(to, msg) => {
                    if let Err(err) = send_fn(to, msg) {
                        // Outbound transport backpressure or channel error is surfaced explicitly.
                        return Err(NodeError::Transport(err));
                    }
                    self.metrics.messages_sent += 1;
                }
                Effect::Apply(apply_item) => {
                    let status_now = self.coordinator.core().status();
                    if status_now.commit_index > self.last_commit_index {
                        self.last_commit_index = status_now.commit_index;
                        if status_now.role == State::Leader
                            && self.failpoints.take(RuntimeFailpoint::AfterDurableMajority)
                        {
                            self.halted = true;
                            return Err(NodeError::FailpointTriggered(
                                RuntimeFailpoint::AfterDurableMajority,
                            ));
                        }
                        if self.failpoints.take(RuntimeFailpoint::AfterCommit) {
                            self.halted = true;
                            return Err(NodeError::FailpointTriggered(
                                RuntimeFailpoint::AfterCommit,
                            ));
                        }
                    }

                    let entry = apply_item.entry;
                    let index = entry.index;
                    let term = entry.term;
                    let (cmd_summary, outcome) = match &entry.kind {
                        EntryKind::Noop => {
                            self.log_digest =
                                log_prefix_digest(self.log_digest, index, term, LogKind::Noop, &[])
                                    .map_err(|e| NodeError::Digest(e.to_string()))?;
                            ("Noop".to_string(), Outcome::Success)
                        }
                        EntryKind::Command(bytes) => {
                            self.log_digest = log_prefix_digest(
                                self.log_digest,
                                index,
                                term,
                                LogKind::Command,
                                bytes,
                            )
                            .map_err(|e| NodeError::Digest(e.to_string()))?;
                            match Request::decode(bytes) {
                                Ok(req) => {
                                    let label = format!("{:?}", req.command);
                                    let out = match self.app.apply(index, &req) {
                                        Ok(resp) => match &resp.outcome {
                                            Ok(_) => Outcome::Success,
                                            Err(apply_err) => {
                                                Outcome::Rejected(map_apply_error(apply_err))
                                            }
                                        },
                                        Err(apply_err) => {
                                            Outcome::Rejected(map_apply_error(&apply_err))
                                        }
                                    };
                                    (label, out)
                                }
                                Err(_) => (
                                    "InvalidRequest".to_string(),
                                    Outcome::Rejected(CommandError::InvalidOutcomeRecord),
                                ),
                            }
                        }
                    };
                    log::info!(
                        "node-{} applied index={} term={} entry={} outcome={:?}",
                        self.config.node_id,
                        index,
                        term,
                        cmd_summary,
                        outcome
                    );

                    let sd =
                        state_digests(&self.app).map_err(|e| NodeError::Digest(e.to_string()))?;
                    let components: Vec<(String, [u8; 32])> = COMPONENT_NAMES
                        .iter()
                        .zip(sd.components.iter())
                        .map(|(&name, &hash)| (name.to_string(), hash))
                        .collect();
                    let record = DigestRecord::new(
                        index,
                        term,
                        self.config.incarnation,
                        self.config.node_id,
                        self.log_digest,
                        sd.state,
                        components,
                    )
                    .map_err(|e| NodeError::Digest(e.to_string()))?;

                    // Record digest BEFORE submitting Input::Applied and before any next apply.
                    if let Err(err) = self.digest_sink.record(record) {
                        self.halted = true;
                        return Err(NodeError::DigestSink(err));
                    }

                    if let Err(err) = self.coordinator.submit(Input::Applied { index, outcome }) {
                        self.halted = true;
                        return Err(NodeError::Protocol(err));
                    }
                    self.metrics.entries_applied += 1;

                    if self
                        .failpoints
                        .take(RuntimeFailpoint::AfterApplyBeforeReply)
                    {
                        self.halted = true;
                        return Err(NodeError::FailpointTriggered(
                            RuntimeFailpoint::AfterApplyBeforeReply,
                        ));
                    }
                }
                Effect::Respond(reply_to, reply) => {
                    self.metrics.client_replies += 1;
                    if let Some(tx) = self.pending_replies.remove(&reply_to) {
                        let _ = tx.send(reply);
                    } else {
                        self.completed_replies.insert(reply_to, reply);
                    }
                }
                Effect::Timer(_) => {}
            }
        }
        Ok(processed)
    }

    /// Inspection endpoint `Status()` (`architecture.md` §8.5).
    pub fn status(&self) -> NodeStatus {
        let core = self.coordinator.core();
        let cs = core.status();
        let last_log_index = core.log().last_index();
        let last_log_term = core.log().term(last_log_index).unwrap_or(0);
        let mut match_index = Vec::new();
        if cs.role == State::Leader {
            for &peer in &self.config.members {
                if peer != self.config.node_id
                    && let Some(p) = core.progress(peer)
                {
                    match_index.push((peer, p.match_index));
                }
            }
        }
        NodeStatus {
            node: self.config.node_id,
            incarnation: self.config.incarnation,
            role: cs.role,
            term: cs.term,
            leader_hint: if cs.role == State::Leader {
                Some(self.config.node_id)
            } else {
                self.leader_hint
            },
            last_log_index,
            last_log_term,
            commit_index: cs.commit_index,
            last_applied: self.coordinator.last_applied(),
            match_index,
            digests_at_last_applied: self.digest_sink.latest().cloned(),
        }
    }

    /// Inspection endpoint `DigestsFrom(index, count)` (`architecture.md` §8.5).
    pub fn digests_from(
        &self,
        from_index: u64,
        count: usize,
    ) -> Result<Vec<DigestRecord>, DigestSinkError> {
        self.digest_sink.digests_from(from_index, count)
    }

    /// Inspection endpoint `DigestHistory()` (`architecture.md` §8.5).
    pub fn digest_history(&self) -> DigestHistorySummary {
        self.digest_sink.summary()
    }
}

/// Commands accepted by the single-owner [`NodeRuntime`] event loop.
enum RuntimeCommand {
    Propose {
        bytes: Vec<u8>,
        reply: oneshot::Sender<Result<oneshot::Receiver<Reply>, NodeError>>,
    },
    Status {
        reply: oneshot::Sender<NodeStatus>,
    },
    DigestsFrom {
        from_index: u64,
        count: usize,
        reply: oneshot::Sender<Result<Vec<DigestRecord>, DigestSinkError>>,
    },
    DigestHistory {
        reply: oneshot::Sender<DigestHistorySummary>,
    },
}

/// Cloneable handle for submitting client proposals to a running [`NodeRuntime`].
#[derive(Clone)]
pub struct NodeClientHandle {
    cmd_tx: mpsc::Sender<RuntimeCommand>,
}

impl NodeClientHandle {
    /// Submits a client request and awaits its apply-stage [`Reply`].
    pub async fn propose(&self, bytes: Vec<u8>) -> Result<Reply, NodeError> {
        let (tx, rx) = oneshot::channel();
        self.cmd_tx
            .send(RuntimeCommand::Propose { bytes, reply: tx })
            .await
            .map_err(|_| NodeError::Halted)?;
        let reply_rx = rx.await.map_err(|_| NodeError::Halted)??;
        reply_rx.await.map_err(|_| NodeError::Halted)
    }
}

/// Async single-owner Tokio runtime handle driving a [`NodeOwner`] and [`PeerTransport`].
pub struct NodeRuntime {
    cmd_tx: mpsc::Sender<RuntimeCommand>,
    shutdown_tx: watch::Sender<bool>,
    task: JoinHandle<Result<(), NodeError>>,
}

impl NodeRuntime {
    /// Returns a cloneable [`NodeClientHandle`] for submitting client proposals.
    pub fn client_handle(&self) -> NodeClientHandle {
        NodeClientHandle {
            cmd_tx: self.cmd_tx.clone(),
        }
    }
    /// Spawns the single-owner Tokio task for `owner` wired to `transport`.
    pub fn spawn<P: PersistencePort + Send + 'static>(
        mut owner: NodeOwner<P>,
        transport: PeerTransport,
        tick_interval: Duration,
    ) -> Self {
        let (outbound, mut inbound_rx, transport_handle) = transport.into_parts();
        let (cmd_tx, mut cmd_rx) = mpsc::channel::<RuntimeCommand>(256);
        let (shutdown_tx, mut shutdown_rx) = watch::channel(false);

        let task = tokio::spawn(async move {
            let mut ticker = tokio::time::interval(tick_interval);
            ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

            let result = loop {
                if let Err(err) = drain_and_forward(&mut owner, &outbound) {
                    break Err(err);
                }

                tokio::select! {
                    biased;
                    _ = shutdown_rx.changed() => {
                        if *shutdown_rx.borrow() {
                            break Ok(());
                        }
                    }
                    _ = ticker.tick() => {
                        if let Err(err) = owner.submit_input(Input::Tick) {
                            break Err(err);
                        }
                    }
                    maybe_msg = inbound_rx.recv() => {
                        match maybe_msg {
                            Some((from, message)) => {
                                if let Err(err) = owner.submit_input(Input::Receive { from, message }) {
                                    break Err(err);
                                }
                            }
                            None => break Ok(()),
                        }
                    }
                    maybe_cmd = cmd_rx.recv() => {
                        match maybe_cmd {
                            Some(RuntimeCommand::Propose { bytes, reply }) => {
                                let res = owner.propose(bytes).map(|(_id, rx)| rx);
                                let _ = reply.send(res);
                            }
                            Some(RuntimeCommand::Status { reply }) => {
                                let _ = reply.send(owner.status());
                            }
                            Some(RuntimeCommand::DigestsFrom { from_index, count, reply }) => {
                                let _ = reply.send(owner.digests_from(from_index, count));
                            }
                            Some(RuntimeCommand::DigestHistory { reply }) => {
                                let _ = reply.send(owner.digest_history());
                            }
                            None => break Ok(()),
                        }
                    }
                }
            };

            transport_handle.shutdown();
            result
        });

        Self {
            cmd_tx,
            shutdown_tx,
            task,
        }
    }

    /// Submits a client command and awaits its [`Reply`].
    pub async fn propose(&self, bytes: Vec<u8>) -> Result<Reply, NodeError> {
        let (tx, rx) = oneshot::channel();
        self.cmd_tx
            .send(RuntimeCommand::Propose { bytes, reply: tx })
            .await
            .map_err(|_| NodeError::Halted)?;
        let reply_rx = rx.await.map_err(|_| NodeError::Halted)??;
        reply_rx.await.map_err(|_| NodeError::Halted)
    }

    /// Queries `Status()` from the single owner.
    pub async fn status(&self) -> Result<NodeStatus, NodeError> {
        let (tx, rx) = oneshot::channel();
        self.cmd_tx
            .send(RuntimeCommand::Status { reply: tx })
            .await
            .map_err(|_| NodeError::Halted)?;
        rx.await.map_err(|_| NodeError::Halted)
    }

    /// Queries `DigestsFrom(from_index, count)` from the single owner.
    pub async fn digests_from(
        &self,
        from_index: u64,
        count: usize,
    ) -> Result<Result<Vec<DigestRecord>, DigestSinkError>, NodeError> {
        let (tx, rx) = oneshot::channel();
        self.cmd_tx
            .send(RuntimeCommand::DigestsFrom {
                from_index,
                count,
                reply: tx,
            })
            .await
            .map_err(|_| NodeError::Halted)?;
        rx.await.map_err(|_| NodeError::Halted)
    }

    /// Queries `DigestHistory()` from the single owner.
    pub async fn digest_history(&self) -> Result<DigestHistorySummary, NodeError> {
        let (tx, rx) = oneshot::channel();
        self.cmd_tx
            .send(RuntimeCommand::DigestHistory { reply: tx })
            .await
            .map_err(|_| NodeError::Halted)?;
        rx.await.map_err(|_| NodeError::Halted)
    }

    /// Signals the runtime loop to stop and awaits its completion.
    pub async fn shutdown(self) -> Result<(), NodeError> {
        let _ = self.shutdown_tx.send(true);
        match self.task.await {
            Ok(res) => res,
            Err(_) => Err(NodeError::Halted),
        }
    }
}

fn drain_and_forward<P: PersistencePort>(
    owner: &mut NodeOwner<P>,
    outbound: &OutboundTransport,
) -> Result<(), NodeError> {
    owner
        .drain_effects(|to, msg| match outbound.send(to, msg) {
            Ok(()) | Err(TransportError::OutboundQueueFull { .. }) => Ok(()),
            Err(other) => Err(other),
        })
        .map(|_| ())
}

fn map_apply_error(err: &ApplyError) -> CommandError {
    match err {
        ApplyError::Invalid(cmd_err) => cmd_err.clone(),
        _ => CommandError::InvalidOutcomeRecord,
    }
}
