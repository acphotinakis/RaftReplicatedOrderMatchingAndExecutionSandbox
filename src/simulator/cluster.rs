//! Deterministic 3-node simulated cluster wiring `EffectCoordinator`,
//! `ReplicationCore`, `AppState`, `SimulatedNetwork`, `SimulatedStorage`,
//! `GlobalObserver`, and `RetryingClient`.
//!
//! All simulation evidence produced by this module is **non-durable** (`Sim`
//! evidence class) and never establishes physical crash durability.

use std::collections::BTreeMap;

use crate::{
    client::{ClientError, ClientReply, ClientStep, RetryingClient},
    common::{CommandError, DigestRecord, Outcome},
    execution::{
        command::{Command, Request},
        digest::{LogDigestError, LogKind, log_prefix_digest, state_digests},
        sessions::ApplyResponse,
        state::AppState,
        validation::ApplyError,
    },
    raft::{
        CoreStatus, Effect, EffectCoordinator, EntryKind, HardState, Input, PersistToken,
        ProtocolError, RaftConfig, RaftCore, ReplicationCore, ReplicationError, Reply, State,
        rpc::Message,
    },
    simulator::{
        CrashOutcome, CrashPolicy, EventScheduler, GlobalObserver, NetworkConfig, NetworkError,
        ObserverViolation, SchedulerError, SimulatedNetwork, SimulatedStorage, StorageError,
    },
};

/// Evidence label for all simulated cluster runs.
pub const SIM_DURABILITY_CLASS: &str = "non-durable";

const COMPONENT_NAMES: [&str; 6] = ["book", "orders", "fills", "accounts", "sessions", "market"];

/// Configuration for a deterministic 3-node [`SimulatedCluster`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClusterConfig {
    /// Fixed 3-node cluster membership.
    pub node_ids: [u64; 3],
    /// Global 64-bit simulation seed.
    pub rng_seed: u64,
    /// Minimum election timeout in logical ticks.
    pub election_timeout_min: u64,
    /// Maximum election timeout in logical ticks.
    pub election_timeout_max: u64,
    /// Logical time units between periodic cluster ticks.
    pub tick_interval: u64,
    /// Logical time delay for simulated storage `sync` completion.
    pub storage_sync_delay: u64,
    /// Network fault and delay configuration.
    pub network: NetworkConfig,
}

impl Default for ClusterConfig {
    fn default() -> Self {
        Self {
            node_ids: [1, 2, 3],
            rng_seed: 0x0000_0000_0000_002A,
            election_timeout_min: 10,
            election_timeout_max: 20,
            tick_interval: 1,
            storage_sync_delay: 1,
            network: NetworkConfig::default(),
        }
    }
}

/// Errors surfaced by [`SimulatedCluster`].
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ClusterError {
    /// Scheduler error.
    #[error("scheduler error: {0}")]
    Scheduler(#[from] SchedulerError),
    /// Network adapter error.
    #[error("network error: {0}")]
    Network(#[from] NetworkError),
    /// Storage adapter error.
    #[error("storage error: {0}")]
    Storage(#[from] StorageError),
    /// Raft replication core error.
    #[error("raft replication error: {0}")]
    Replication(#[from] ReplicationError),
    /// Pure effect coordinator protocol error.
    #[error("effect coordinator error: {0}")]
    Protocol(#[from] ProtocolError),
    /// Global observer detected an invariant or digest violation.
    #[error("observer violation: {0}")]
    Observer(#[from] ObserverViolation),
    /// Canonical digest encoding error.
    #[error("digest error: {0}")]
    Digest(String),
    /// Client state machine error.
    #[error("client error: {0}")]
    Client(#[from] ClientError),
    /// Referenced node does not exist in the cluster.
    #[error("unknown cluster node {0}")]
    UnknownNode(u64),
    /// Client request did not reach a definitive outcome within the step budget.
    #[error("client request timed out after {steps} simulation steps")]
    StepBudgetExhausted {
        /// Maximum steps allowed.
        steps: usize,
    },
}

impl From<LogDigestError> for ClusterError {
    fn from(err: LogDigestError) -> Self {
        Self::Digest(err.to_string())
    }
}

/// Events scheduled on the [`SimulatedCluster`] priority queue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClusterEvent {
    /// Periodic logical clock tick for `node_id`.
    Tick {
        /// Target node identifier.
        node_id: u64,
    },
    /// Network RPC delivery to `to`.
    DeliverMessage {
        /// Sender node identifier.
        from: u64,
        /// Recipient node identifier.
        to: u64,
        /// Pure RPC message.
        message: Message,
    },
    /// Simulated storage synchronization completion for `token`.
    PersistComplete {
        /// Node identifier.
        node_id: u64,
        /// Persistence batch token.
        token: PersistToken,
    },
}

struct SimulatedNode {
    node_id: u64,
    incarnation: u64,
    crashed: bool,
    coordinator: Option<EffectCoordinator<ReplicationCore>>,
    storage: SimulatedStorage,
    app: AppState,
    log_digest: [u8; 32],
    applied_responses: BTreeMap<u64, ApplyResponse>,
}

/// Deterministic 3-node Raft + matching + observer cluster simulation.
pub struct SimulatedCluster {
    config: ClusterConfig,
    scheduler: EventScheduler<ClusterEvent>,
    network: SimulatedNetwork,
    observer: GlobalObserver,
    nodes: BTreeMap<u64, SimulatedNode>,
    next_reply_handle: u64,
    client_replies: BTreeMap<u64, ClientReply>,
    drop_next_responses: u64,
}

impl SimulatedCluster {
    /// Initializes a 3-node simulated cluster and schedules initial ticks.
    pub fn new(config: ClusterConfig) -> Result<Self, ClusterError> {
        let mut scheduler = EventScheduler::new(config.rng_seed);
        let network = SimulatedNetwork::new(config.network)?;
        let observer = GlobalObserver::new();
        let mut nodes = BTreeMap::new();

        for &node_id in &config.node_ids {
            let node_seed = scheduler.rng_mut().next_u64();
            let core = ReplicationCore::new(
                RaftConfig {
                    node_id,
                    rng_seed: node_seed,
                },
                config.node_ids,
                HardState {
                    current_term: 0,
                    voted_for: None,
                },
                Vec::new(),
                0,
                config.election_timeout_min,
                config.election_timeout_max,
            )?;
            let coord = core.into_coordinator();
            nodes.insert(
                node_id,
                SimulatedNode {
                    node_id,
                    incarnation: 1,
                    crashed: false,
                    coordinator: Some(coord),
                    storage: SimulatedStorage::new(),
                    app: AppState::new(),
                    log_digest: [0u8; 32],
                    applied_responses: BTreeMap::new(),
                },
            );
            scheduler.schedule_at(config.tick_interval, ClusterEvent::Tick { node_id })?;
        }

        Ok(Self {
            config,
            scheduler,
            network,
            observer,
            nodes,
            next_reply_handle: 1,
            client_replies: BTreeMap::new(),
            drop_next_responses: 0,
        })
    }

    /// Returns the non-durable evidence label (`"non-durable"`).
    pub fn durability_class(&self) -> &'static str {
        SIM_DURABILITY_CLASS
    }

    /// Returns the current virtual simulation timestamp.
    pub fn now(&self) -> u64 {
        self.scheduler.now()
    }

    /// Returns a read-only reference to the [`GlobalObserver`].
    pub fn observer(&self) -> &GlobalObserver {
        &self.observer
    }

    /// Returns a mutable reference to the [`GlobalObserver`] (e.g., for mismatch tests).
    pub fn observer_mut(&mut self) -> &mut GlobalObserver {
        &mut self.observer
    }

    /// Returns a read-only reference to the [`SimulatedNetwork`].
    pub fn network(&self) -> &SimulatedNetwork {
        &self.network
    }

    /// Returns a mutable reference to the [`SimulatedNetwork`].
    pub fn network_mut(&mut self) -> &mut SimulatedNetwork {
        &mut self.network
    }

    /// Returns mutable access to the simulation PRNG.
    pub fn rng_mut(&mut self) -> &mut crate::common::DeterministicRng {
        self.scheduler.rng_mut()
    }

    /// Arms response-loss injection for the next `count` client `Effect::Respond` deliveries.
    pub fn drop_next_client_responses(&mut self, count: u64) {
        self.drop_next_responses = self.drop_next_responses.saturating_add(count);
    }

    /// Takes a completed client reply for `reply_handle`, if available.
    pub fn take_client_reply(&mut self, reply_handle: u64) -> Option<ClientReply> {
        self.client_replies.remove(&reply_handle)
    }

    /// Returns the status of `node_id`, or `None` if unknown or crashed.
    pub fn node_status(&self, node_id: u64) -> Option<CoreStatus> {
        self.nodes
            .get(&node_id)
            .filter(|n| !n.crashed)
            .and_then(|n| n.coordinator.as_ref().map(|c| c.core().status()))
    }

    /// Returns the `AppState` of `node_id`.
    pub fn node_app_state(&self, node_id: u64) -> Option<&AppState> {
        self.nodes.get(&node_id).map(|n| &n.app)
    }

    /// Returns the `node_id` of the active leader with the highest term, if any.
    pub fn leader_id(&self) -> Option<u64> {
        self.nodes
            .values()
            .filter(|n| !n.crashed)
            .filter_map(|n| {
                n.coordinator.as_ref().and_then(|c| {
                    let s = c.core().status();
                    (s.role == State::Leader).then_some((s.term, n.node_id))
                })
            })
            .max_by_key(|&(term, _)| term)
            .map(|(_, id)| id)
    }

    /// Crashes `node_id` using `policy` (`CrashPolicy::DropUnsynced` or `Seeded`),
    /// dropping all volatile Raft/application state while preserving synchronized storage.
    pub fn crash_node(
        &mut self,
        node_id: u64,
        policy: CrashPolicy,
    ) -> Result<CrashOutcome, ClusterError> {
        let rng = self.scheduler.rng_mut();
        let node = self
            .nodes
            .get_mut(&node_id)
            .ok_or(ClusterError::UnknownNode(node_id))?;
        node.crashed = true;
        node.coordinator = None;
        node.app = AppState::new();
        node.log_digest = [0u8; 32];
        node.applied_responses.clear();
        Ok(node.storage.crash(rng, policy)?)
    }

    /// Restarts a crashed `node_id` from recovered storage, incrementing its
    /// incarnation and scheduling ticks.
    pub fn restart_node(&mut self, node_id: u64) -> Result<(), ClusterError> {
        let node_seed = self.scheduler.rng_mut().next_u64();
        let node = self
            .nodes
            .get_mut(&node_id)
            .ok_or(ClusterError::UnknownNode(node_id))?;
        let recovered = node.storage.recover()?;
        let hard = recovered.hard_state.unwrap_or(HardState {
            current_term: 0,
            voted_for: None,
        });
        let core = ReplicationCore::new(
            RaftConfig {
                node_id,
                rng_seed: node_seed,
            },
            self.config.node_ids,
            hard,
            recovered.entries,
            0,
            self.config.election_timeout_min,
            self.config.election_timeout_max,
        )?;
        node.incarnation = node.incarnation.saturating_add(1);
        node.crashed = false;
        node.coordinator = Some(core.into_coordinator());
        node.app = AppState::new();
        node.log_digest = [0u8; 32];
        node.applied_responses.clear();

        self.scheduler
            .schedule_after(self.config.tick_interval, ClusterEvent::Tick { node_id })?;
        Ok(())
    }

    /// Submits canonical proposal bytes to `node_id`, returning a `reply_to` handle.
    pub fn submit_proposal(&mut self, node_id: u64, bytes: Vec<u8>) -> Result<u64, ClusterError> {
        let reply_to = self.next_reply_handle;
        self.next_reply_handle = self.next_reply_handle.saturating_add(1);

        let node = self
            .nodes
            .get_mut(&node_id)
            .ok_or(ClusterError::UnknownNode(node_id))?;
        if node.crashed {
            self.client_replies.insert(reply_to, ClientReply::Timeout);
            return Ok(reply_to);
        }
        if let Some(coord) = node.coordinator.as_mut() {
            coord.submit(Input::Propose { bytes, reply_to })?;
            self.drain_node_effects(node_id)?;
        }
        Ok(reply_to)
    }

    /// Pops and processes one event from the deterministic scheduler.
    pub fn step_one(&mut self) -> Result<bool, ClusterError> {
        let Some(scheduled) = self.scheduler.pop_next() else {
            return Ok(false);
        };
        match scheduled.event {
            ClusterEvent::Tick { node_id } => {
                let is_crashed = self.nodes.get(&node_id).is_none_or(|n| n.crashed);
                if !is_crashed {
                    if let Some(coord) = self
                        .nodes
                        .get_mut(&node_id)
                        .and_then(|n| n.coordinator.as_mut())
                    {
                        coord.submit(Input::Tick)?;
                    }
                    self.drain_node_effects(node_id)?;
                    self.scheduler.schedule_after(
                        self.config.tick_interval,
                        ClusterEvent::Tick { node_id },
                    )?;
                }
            }
            ClusterEvent::DeliverMessage { from, to, message } => {
                let is_crashed = self.nodes.get(&to).is_none_or(|n| n.crashed);
                if !is_crashed {
                    if let Some(coord) =
                        self.nodes.get_mut(&to).and_then(|n| n.coordinator.as_mut())
                    {
                        coord.submit(Input::Receive { from, message })?;
                    }
                    self.drain_node_effects(to)?;
                }
            }
            ClusterEvent::PersistComplete { node_id, token } => {
                let is_crashed = self.nodes.get(&node_id).is_none_or(|n| n.crashed);
                if !is_crashed {
                    if let Some(node) = self.nodes.get_mut(&node_id) {
                        node.storage.sync(token)?;
                        self.observer.observe_persist_completed(node_id, token);
                        if let Some(coord) = node.coordinator.as_mut() {
                            coord.submit(Input::PersistCompleted(token))?;
                        }
                    }
                    self.drain_node_effects(node_id)?;
                }
            }
        }
        Ok(true)
    }

    /// Runs up to `steps` scheduler events.
    pub fn run_steps(&mut self, steps: usize) -> Result<(), ClusterError> {
        for _ in 0..steps {
            if !self.step_one()? {
                break;
            }
        }
        Ok(())
    }

    /// Runs simulation steps until a leader is elected or `max_steps` is reached.
    pub fn elect_leader(&mut self, max_steps: usize) -> Result<Option<u64>, ClusterError> {
        for _ in 0..max_steps {
            if let Some(leader) = self.leader_id() {
                return Ok(Some(leader));
            }
            if !self.step_one()? {
                break;
            }
        }
        Ok(self.leader_id())
    }

    /// Drives a [`RetryingClient`] request end-to-end with automatic retry on
    /// `NotLeader`, `Retryable`, and response-loss timeouts until a definitive
    /// [`ApplyResponse`] is received.
    pub fn run_client_request(
        &mut self,
        client: &mut RetryingClient,
        command: Command,
        attempt_timeout_ticks: u64,
        max_steps: usize,
    ) -> Result<ApplyResponse, ClusterError> {
        let (mut target, mut bytes) = client.prepare_request(command)?;
        let mut steps_used = 0usize;

        while steps_used < max_steps {
            let reply_handle = self.submit_proposal(target, bytes.clone())?;
            let deadline = self.now().saturating_add(attempt_timeout_ticks);

            let reply = loop {
                if let Some(r) = self.client_replies.remove(&reply_handle) {
                    break r;
                }
                if self.now() >= deadline || steps_used >= max_steps {
                    break ClientReply::Timeout;
                }
                if !self.step_one()? {
                    break ClientReply::Timeout;
                }
                steps_used += 1;
            };

            match client.on_reply(reply, self.scheduler.rng_mut()) {
                ClientStep::Completed(resp) => return Ok(resp),
                ClientStep::Retry {
                    target: next_target,
                    bytes: next_bytes,
                    backoff_ticks,
                } => {
                    let resume_at = self.now().saturating_add(backoff_ticks);
                    while self.now() < resume_at && steps_used < max_steps {
                        if !self.step_one()? {
                            break;
                        }
                        steps_used += 1;
                    }
                    target = next_target;
                    bytes = next_bytes;
                }
            }
        }

        Err(ClusterError::StepBudgetExhausted { steps: max_steps })
    }

    fn drain_node_effects(&mut self, node_id: u64) -> Result<(), ClusterError> {
        loop {
            let next = {
                let node = self
                    .nodes
                    .get_mut(&node_id)
                    .ok_or(ClusterError::UnknownNode(node_id))?;
                let Some(coord) = node.coordinator.as_mut() else {
                    return Ok(());
                };
                coord.next_effect()?
            };

            let Some(effect) = next else {
                break;
            };

            match effect {
                Effect::Persist(batch) => {
                    let token = batch.token;
                    self.observer.observe_persist_batch(node_id, token);
                    let node = self
                        .nodes
                        .get_mut(&node_id)
                        .ok_or(ClusterError::UnknownNode(node_id))?;
                    node.storage.write(batch)?;
                    self.scheduler.schedule_after(
                        self.config.storage_sync_delay,
                        ClusterEvent::PersistComplete { node_id, token },
                    )?;
                }
                Effect::Send(to, message) => {
                    let now = self.scheduler.now();
                    let deliveries =
                        self.network
                            .send(now, node_id, to, message, self.scheduler.rng_mut())?;
                    for d in deliveries {
                        self.scheduler.schedule_at(
                            d.deliver_at,
                            ClusterEvent::DeliverMessage {
                                from: d.from,
                                to: d.to,
                                message: d.message,
                            },
                        )?;
                    }
                }
                Effect::Apply(apply_item) => {
                    let entry = apply_item.entry;
                    let index = entry.index;
                    let term = entry.term;
                    let node = self
                        .nodes
                        .get_mut(&node_id)
                        .ok_or(ClusterError::UnknownNode(node_id))?;
                    let incarnation = node.incarnation;

                    let (outcome, fills) = match &entry.kind {
                        EntryKind::Noop => {
                            node.log_digest = log_prefix_digest(
                                node.log_digest,
                                index,
                                term,
                                LogKind::Noop,
                                &[],
                            )?;
                            (Outcome::Success, Vec::new())
                        }
                        EntryKind::Command(bytes) => {
                            node.log_digest = log_prefix_digest(
                                node.log_digest,
                                index,
                                term,
                                LogKind::Command,
                                bytes,
                            )?;
                            match Request::decode(bytes) {
                                Ok(req) => match node.app.apply(index, &req) {
                                    Ok(resp) => {
                                        let (outcome, fills) = match &resp.outcome {
                                            Ok(book_res) => {
                                                (Outcome::Success, book_res.fills.clone())
                                            }
                                            Err(apply_err) => (
                                                Outcome::Rejected(map_apply_error(apply_err)),
                                                Vec::new(),
                                            ),
                                        };
                                        node.applied_responses.insert(index, resp);
                                        (outcome, fills)
                                    }
                                    Err(apply_err) => {
                                        (Outcome::Rejected(map_apply_error(&apply_err)), Vec::new())
                                    }
                                },
                                Err(_) => (
                                    Outcome::Rejected(CommandError::InvalidOutcomeRecord),
                                    Vec::new(),
                                ),
                            }
                        }
                    };

                    let sd = state_digests(&node.app)
                        .map_err(|e| ClusterError::Digest(e.to_string()))?;
                    let components: Vec<(String, [u8; 32])> = COMPONENT_NAMES
                        .iter()
                        .zip(sd.components.iter())
                        .map(|(&name, &hash)| (name.to_string(), hash))
                        .collect();
                    let record = DigestRecord::new(
                        index,
                        term,
                        incarnation,
                        node_id,
                        node.log_digest,
                        sd.state,
                        components,
                    )
                    .map_err(|e| ClusterError::Digest(e.to_string()))?;

                    self.observer.record_digest(record)?;
                    self.observer
                        .observe_app_state(node_id, &node.app, &fills)?;

                    if let Some(coord) = node.coordinator.as_mut() {
                        coord.submit(Input::Applied { index, outcome })?;
                    }
                }
                Effect::Respond(reply_to, reply) => {
                    let client_reply = if self.drop_next_responses > 0 {
                        self.drop_next_responses -= 1;
                        ClientReply::Timeout
                    } else {
                        match reply {
                            Reply::NotLeader => ClientReply::NotLeader {
                                leader_hint: self.leader_id(),
                            },
                            Reply::Retryable => ClientReply::Retryable,
                            Reply::Applied { index, outcome, .. } => {
                                let stored = self
                                    .nodes
                                    .get(&node_id)
                                    .and_then(|n| n.applied_responses.get(&index).cloned());
                                match stored {
                                    Some(resp) => ClientReply::Outcome(resp),
                                    None => {
                                        let _ = outcome;
                                        ClientReply::Retryable
                                    }
                                }
                            }
                        }
                    };
                    self.client_replies.insert(reply_to, client_reply);
                }
                Effect::Timer(_) => {}
            }
        }

        // Observe node-level Raft invariants (election safety, term monotonicity, commit monotonicity) after draining effects.
        if let Some(node) = self.nodes.get(&node_id)
            && !node.crashed
            && let Some(coord) = node.coordinator.as_ref()
        {
            let status = coord.core().status();
            self.observer.observe_term(node_id, status.term)?;
            if status.role == State::Leader {
                self.observer.observe_leader(status.term, node_id)?;
            }
            self.observer.observe_commit_index(
                node_id,
                node.incarnation,
                status.commit_index,
                coord.core().log().last_index(),
            )?;
        }

        Ok(())
    }
}

fn map_apply_error(err: &ApplyError) -> CommandError {
    match err {
        ApplyError::Invalid(cmd_err) => cmd_err.clone(),
        _ => CommandError::InvalidOutcomeRecord,
    }
}
