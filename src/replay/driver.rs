//! Lockstep cluster replay driver (`execution-model.md` §10–11, `m06-t02`).
//!
//! Distinct from `m01`'s pure `market::replay::BarReplay` iterator: this module
//! drives `Genesis` and normalized trace/bar payloads through two distinct
//! `RetryingClient` identities (`publisher` and `strategy`), enforcing
//! apply-stage waits and identical canonical bytes on every retry.

use std::collections::BTreeMap;

use thiserror::Error;

use crate::client::{ClientAttempt, ClientError, ClientReply, ClientStep, RetryingClient};
use crate::common::{DeterministicRng, MarketConfig};
use crate::execution::{
    command::{Command, Genesis},
    sessions::ApplyResponse,
};
use crate::market::bar_adapter::{
    BarError, ClosedBar, IntentDisposition, NotSubmittedReason, OrderIntent, StrategyCallback,
};
use crate::market::replay::{BarReplay, ReplayAction};
use crate::market::trace::VerifiedTrace;
use crate::node::NodeRuntime;
use crate::raft::Reply;

/// Port used by [`LockstepReplayDriver`] to submit canonical request bytes to a node.
pub trait ClusterSubmitter {
    /// Submits `request_bytes` to `target_node` and returns the node's [`ClientReply`].
    fn submit_bytes(&mut self, target_node: u64, request_bytes: Vec<u8>) -> ClientReply;
}

/// [`ClusterSubmitter`] adapter backed by live [`NodeRuntime`] handles.
pub struct NodeRuntimeSubmitter<'a> {
    nodes: &'a BTreeMap<u64, NodeRuntime>,
    handle: tokio::runtime::Handle,
}

impl<'a> NodeRuntimeSubmitter<'a> {
    /// Wraps a map of live [`NodeRuntime`] handles and a Tokio runtime handle.
    pub fn new(nodes: &'a BTreeMap<u64, NodeRuntime>, handle: tokio::runtime::Handle) -> Self {
        Self { nodes, handle }
    }
}

impl ClusterSubmitter for NodeRuntimeSubmitter<'_> {
    fn submit_bytes(&mut self, target_node: u64, request_bytes: Vec<u8>) -> ClientReply {
        let Some(rt) = self.nodes.get(&target_node) else {
            return ClientReply::Timeout;
        };
        match self.handle.block_on(rt.propose(request_bytes)) {
            Ok(Reply::Applied { outcome, .. }) => ClientReply::Outcome(ApplyResponse {
                duplicate: false,
                outcome: match outcome {
                    crate::common::Outcome::Success => {
                        Ok(crate::execution::book::BookResult { fills: Vec::new() })
                    }
                    crate::common::Outcome::Rejected(err) => {
                        Err(crate::execution::validation::ApplyError::Invalid(err))
                    }
                },
            }),
            Ok(Reply::NotLeader) => ClientReply::NotLeader { leader_hint: None },
            Ok(Reply::Retryable) => ClientReply::Retryable,
            Err(_) => ClientReply::Timeout,
        }
    }
}

/// Typed errors surfaced by [`LockstepReplayDriver`].
#[derive(Debug, Error)]
pub enum ReplayDriverError {
    /// Client state machine error.
    #[error("client error: {0}")]
    Client(#[from] ClientError),

    /// Bar adapter or reveal schedule error.
    #[error("bar replay error: {0}")]
    Bar(#[from] BarError),

    /// Publisher and strategy client IDs must be distinct (`execution-model.md` §11).
    #[error("publisher_id and strategy_client_id must be distinct (both were {0})")]
    DuplicateClientIdentity(u64),

    /// Retry budget exhausted before receiving a definitive apply-stage outcome.
    #[error("request exceeded max_attempts_per_request ({max_attempts}) for client {client_id}")]
    RetryBudgetExhausted {
        /// Client ID whose request stalled.
        client_id: u64,
        /// Configured maximum attempts.
        max_attempts: usize,
    },
}

/// Summary of a lockstep bar-replay run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BarReplayReport {
    /// Definitive apply outcome for `Genesis`.
    pub genesis_outcome: ApplyResponse,
    /// Number of `MarketEvent` commands committed and applied.
    pub market_events_applied: usize,
    /// Number of `SubmitOrder` commands committed and applied.
    pub orders_applied: usize,
    /// Intents withheld at the final bar (`NoNextBar`).
    pub not_submitted: Vec<(OrderIntent, NotSubmittedReason)>,
    /// Full publisher retry/attempt audit log.
    pub publisher_history: Vec<ClientAttempt>,
    /// Full strategy client retry/attempt audit log.
    pub strategy_history: Vec<ClientAttempt>,
}

/// Summary of a normalized [`VerifiedTrace`] replay run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraceReplayReport {
    /// Definitive apply outcome for `Genesis`.
    pub genesis_outcome: ApplyResponse,
    /// Number of normalized trace payloads committed and applied.
    pub payloads_applied: usize,
    /// Full publisher retry/attempt audit log.
    pub publisher_history: Vec<ClientAttempt>,
    /// Full strategy client retry/attempt audit log.
    pub strategy_history: Vec<ClientAttempt>,
}

/// Single-process lockstep replay driver owning two distinct [`RetryingClient`]s.
pub struct LockstepReplayDriver {
    publisher: RetryingClient,
    strategy_client: RetryingClient,
    rng: DeterministicRng,
    max_attempts_per_request: usize,
}

impl LockstepReplayDriver {
    /// Creates a new lockstep driver with two distinct client identities and a seeded PRNG.
    pub fn new(
        publisher_id: u64,
        strategy_client_id: u64,
        peers: Vec<u64>,
        initial_leader_hint: Option<u64>,
        rng_seed: u64,
        max_attempts_per_request: usize,
    ) -> Result<Self, ReplayDriverError> {
        if publisher_id == strategy_client_id {
            return Err(ReplayDriverError::DuplicateClientIdentity(publisher_id));
        }
        let publisher = RetryingClient::new(publisher_id, peers.clone(), initial_leader_hint)?;
        let strategy_client = RetryingClient::new(strategy_client_id, peers, initial_leader_hint)?;
        Ok(Self {
            publisher,
            strategy_client,
            rng: DeterministicRng::new(rng_seed),
            max_attempts_per_request: max_attempts_per_request.max(1),
        })
    }

    /// Returns a reference to the market publisher client.
    pub fn publisher(&self) -> &RetryingClient {
        &self.publisher
    }

    /// Returns a reference to the strategy order client.
    pub fn strategy_client(&self) -> &RetryingClient {
        &self.strategy_client
    }

    /// Submits one [`Command`] in lockstep, retrying with identical canonical bytes
    /// until an apply-stage [`ApplyResponse`] is received.
    pub fn submit_command(
        &mut self,
        submitter: &mut dyn ClusterSubmitter,
        use_publisher: bool,
        command: Command,
    ) -> Result<ApplyResponse, ReplayDriverError> {
        let client = if use_publisher {
            &mut self.publisher
        } else {
            &mut self.strategy_client
        };
        let (target, bytes) = client.prepare_request(command)?;
        drive_until_applied(
            client,
            submitter,
            &mut self.rng,
            self.max_attempts_per_request,
            target,
            bytes,
        )
    }

    /// Submits pre-encoded canonical `Request` bytes in lockstep, retrying with
    /// the exact original bytes on `NotLeader`, `Retryable`, or `Timeout`.
    pub fn submit_encoded(
        &mut self,
        submitter: &mut dyn ClusterSubmitter,
        use_publisher: bool,
        bytes: Vec<u8>,
    ) -> Result<ApplyResponse, ReplayDriverError> {
        let client = if use_publisher {
            &mut self.publisher
        } else {
            &mut self.strategy_client
        };
        let (target, orig_bytes) = client.prepare_encoded_request(bytes)?;
        drive_until_applied(
            client,
            submitter,
            &mut self.rng,
            self.max_attempts_per_request,
            target,
            orig_bytes,
        )
    }

    /// Runs a full lockstep bar replay:
    /// 1. Submit `Genesis` via `publisher` and await apply.
    /// 2. Drive `BarReplay`, submitting each `MarketEvent` via `publisher`, awaiting apply.
    /// 3. Submit each `IntentDisposition::Submit(order)` via `strategy_client`, awaiting apply.
    /// 4. Record any final-bar `IntentDisposition::NotSubmitted` (`NoNextBar`) without submitting.
    pub fn run_bar_lockstep<S: StrategyCallback>(
        &mut self,
        submitter: &mut dyn ClusterSubmitter,
        market: &MarketConfig,
        bars: &[ClosedBar],
        strategy: S,
    ) -> Result<(BarReplayReport, S), ReplayDriverError> {
        let genesis_outcome =
            self.submit_command(submitter, true, Command::Genesis(market.to_genesis()))?;
        log::info!("replay: Genesis applied ({:?})", genesis_outcome);

        let mut replay = BarReplay::new(bars, market.bar_parameters(), strategy, 1)?;
        let mut market_events_applied = 0usize;
        let mut orders_applied = 0usize;
        let mut not_submitted = Vec::new();

        while let Some(action) = replay.next_action()? {
            match action {
                ReplayAction::Market(event) => {
                    self.submit_command(submitter, true, Command::MarketEvent(event))?;
                    market_events_applied += 1;
                }
                ReplayAction::Decision(dispositions) => {
                    for disp in dispositions {
                        match disp {
                            IntentDisposition::Submit(order) => {
                                log::info!(
                                    "replay: submitting order side={:?} qty={} price={} client={}",
                                    order.side,
                                    order.qty,
                                    order.limit_px,
                                    self.strategy_client.client_id()
                                );
                                let order_resp = self.submit_command(
                                    submitter,
                                    false,
                                    Command::SubmitOrder(order),
                                )?;
                                orders_applied += 1;
                                log::info!(
                                    "replay: order #{} applied ({:?})",
                                    orders_applied,
                                    order_resp
                                );
                            }
                            IntentDisposition::NotSubmitted { intent, reason } => {
                                log::info!("replay: order not submitted ({:?})", reason);
                                not_submitted.push((intent, reason));
                            }
                        }
                    }
                }
            }
        }
        log::info!(
            "replay: complete (market_events={}, orders_applied={}, not_submitted={})",
            market_events_applied,
            orders_applied,
            not_submitted.len()
        );

        let strategy_out = replay.into_strategy();
        let report = BarReplayReport {
            genesis_outcome,
            market_events_applied,
            orders_applied,
            not_submitted,
            publisher_history: self.publisher.history().to_vec(),
            strategy_history: self.strategy_client.history().to_vec(),
        };
        Ok((report, strategy_out))
    }

    /// Replays `Genesis` (via `strategy_client`) followed by every normalized
    /// canonical payload in `trace` (via `publisher`) in lockstep.
    pub fn run_verified_trace(
        &mut self,
        submitter: &mut dyn ClusterSubmitter,
        genesis: Genesis,
        trace: &VerifiedTrace,
    ) -> Result<TraceReplayReport, ReplayDriverError> {
        let genesis_outcome = self.submit_command(submitter, false, Command::Genesis(genesis))?;
        let mut payloads_applied = 0usize;
        for payload in trace.payloads() {
            self.submit_encoded(submitter, true, payload.clone())?;
            payloads_applied += 1;
        }
        Ok(TraceReplayReport {
            genesis_outcome,
            payloads_applied,
            publisher_history: self.publisher.history().to_vec(),
            strategy_history: self.strategy_client.history().to_vec(),
        })
    }
}

fn drive_until_applied(
    client: &mut RetryingClient,
    submitter: &mut dyn ClusterSubmitter,
    rng: &mut DeterministicRng,
    max_attempts: usize,
    mut target: u64,
    mut bytes: Vec<u8>,
) -> Result<ApplyResponse, ReplayDriverError> {
    let client_id = client.client_id();
    for _ in 0..max_attempts {
        let reply = submitter.submit_bytes(target, bytes.clone());
        match client.on_reply(reply, rng) {
            ClientStep::Completed(resp) => return Ok(resp),
            ClientStep::Retry {
                target: next_target,
                bytes: retry_bytes,
                backoff_ticks: _,
            } => {
                target = next_target;
                bytes = retry_bytes;
            }
        }
    }
    Err(ReplayDriverError::RetryBudgetExhausted {
        client_id,
        max_attempts,
    })
}
