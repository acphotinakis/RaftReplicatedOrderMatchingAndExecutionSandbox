//! Retrying client state machine for idempotent Raft command submission.
//!
//! Implements the client retry protocol in `execution-model.md` §10:
//! - Each logical request is encoded once into canonical bytes with `(client_id, request_sequence)`.
//! - Retries on `NotLeader`, `Retryable`, or response loss/timeout reuse the exact same bytes.
//! - Only a definitive apply-stage `ApplyResponse` advances `next_sequence`.

use crate::{
    Command,
    common::DeterministicRng,
    execution::command::Request,
    execution::{command::SCHEMA_VERSION, sessions::ApplyResponse},
};

/// Errors returned by [`RetryingClient`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ClientError {
    /// Attempted to start a new request while a previous request is still pending.
    #[error("client already has an in-flight request")]
    RequestInFlight,
    /// Client was configured with an empty cluster member list.
    #[error("client requires at least one cluster member")]
    EmptyCluster,
}

/// Reply surfaced to the retrying client from a cluster node or timeout handler.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClientReply {
    /// Definitive apply-stage outcome from the leader.
    Outcome(ApplyResponse),
    /// Target node is not currently leader; optional hint of who may be leader.
    NotLeader {
        /// Optional hinted leader node id.
        leader_hint: Option<u64>,
    },
    /// Leadership changed while the request was pending; outcome is unknown.
    Retryable,
    /// Response was lost in transit or timed out before arrival.
    Timeout,
}

/// Next action returned by [`RetryingClient::on_reply`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClientStep {
    /// Request completed definitively; `next_sequence` has advanced.
    Completed(ApplyResponse),
    /// Request was not definitively resolved; retry the identical canonical bytes at `target`.
    Retry {
        /// Node identifier to send the retry to.
        target: u64,
        /// Identical canonical request bytes.
        bytes: Vec<u8>,
        /// Suggested backoff delay in logical ticks.
        backoff_ticks: u64,
    },
}

/// Audit record of one client attempt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientAttempt {
    /// Sequence number of the request.
    pub request_sequence: u64,
    /// Target node contacted on this attempt.
    pub target: u64,
    /// Attempt number (1-based).
    pub attempt: u64,
    /// Outcome observed for this attempt (`None` if still pending).
    pub reply: Option<ClientReply>,
}

#[derive(Debug, Clone)]
struct PendingRequest {
    request_sequence: u64,
    bytes: Vec<u8>,
    attempts: u64,
    target_index: usize,
}

/// Single-outstanding-request retrying client (`D-09`, `execution-model.md` §10).
#[derive(Debug, Clone)]
pub struct RetryingClient {
    client_id: u64,
    peers: Vec<u64>,
    leader_hint: Option<u64>,
    next_sequence: u64,
    max_backoff_ticks: u64,
    pending: Option<PendingRequest>,
    history: Vec<ClientAttempt>,
}

impl RetryingClient {
    /// Creates a new retrying client starting at `request_sequence = 1`.
    pub fn new(
        client_id: u64,
        peers: Vec<u64>,
        initial_leader_hint: Option<u64>,
    ) -> Result<Self, ClientError> {
        if peers.is_empty() {
            return Err(ClientError::EmptyCluster);
        }
        Ok(Self {
            client_id,
            peers,
            leader_hint: initial_leader_hint,
            next_sequence: 1,
            max_backoff_ticks: 16,
            pending: None,
            history: Vec::new(),
        })
    }

    /// Returns the client's fixed identifier.
    pub fn client_id(&self) -> u64 {
        self.client_id
    }

    /// Returns the next request sequence number to be assigned.
    pub fn next_sequence(&self) -> u64 {
        self.next_sequence
    }

    /// Returns `true` when no request is currently in flight.
    pub fn is_idle(&self) -> bool {
        self.pending.is_none()
    }

    /// Returns the recorded attempt history for `G4` / `F07` auditability.
    pub fn history(&self) -> &[ClientAttempt] {
        &self.history
    }

    /// Encodes `command` once with `(client_id, next_sequence)` and returns `(target, bytes)`.
    pub fn prepare_request(&mut self, command: Command) -> Result<(u64, Vec<u8>), ClientError> {
        if self.pending.is_some() {
            return Err(ClientError::RequestInFlight);
        }
        let req = Request {
            schema_version: SCHEMA_VERSION,
            client_id: self.client_id,
            request_sequence: self.next_sequence,
            command,
        };
        let bytes = req.encode();
        self.prepare_encoded_request(bytes)
    }

    /// Submits pre-encoded canonical [`Request`] bytes using `(client_id, next_sequence)`
    /// and retains the exact original bytes for any retry (`m06-t02`).
    pub fn prepare_encoded_request(
        &mut self,
        bytes: Vec<u8>,
    ) -> Result<(u64, Vec<u8>), ClientError> {
        if self.pending.is_some() {
            return Err(ClientError::RequestInFlight);
        }
        let target_index = self
            .leader_hint
            .and_then(|hint| self.peers.iter().position(|&p| p == hint))
            .unwrap_or(0);
        let target = self.peers[target_index];

        self.history.push(ClientAttempt {
            request_sequence: self.next_sequence,
            target,
            attempt: 1,
            reply: None,
        });
        self.pending = Some(PendingRequest {
            request_sequence: self.next_sequence,
            bytes: bytes.clone(),
            attempts: 1,
            target_index,
        });
        Ok((target, bytes))
    }

    /// Returns the exact canonical bytes currently in flight, if any.
    pub fn pending_bytes(&self) -> Option<&[u8]> {
        self.pending.as_ref().map(|p| p.bytes.as_slice())
    }

    /// Processes a reply or timeout for the current in-flight request.
    ///
    /// Panics if called when no request is in flight (`is_idle()`).
    pub fn on_reply(&mut self, reply: ClientReply, rng: &mut DeterministicRng) -> ClientStep {
        let mut pending = self
            .pending
            .take()
            .expect("on_reply called with no pending request");

        if let Some(last) = self.history.last_mut() {
            last.reply = Some(reply.clone());
        }

        match reply {
            ClientReply::Outcome(apply_resp) => {
                self.next_sequence = self.next_sequence.saturating_add(1);
                ClientStep::Completed(apply_resp)
            }
            ClientReply::NotLeader { leader_hint } => {
                if let Some(hint) = leader_hint {
                    self.leader_hint = Some(hint);
                    if let Some(pos) = self.peers.iter().position(|&p| p == hint) {
                        pending.target_index = pos;
                    } else {
                        pending.target_index = (pending.target_index + 1) % self.peers.len();
                    }
                } else {
                    pending.target_index = (pending.target_index + 1) % self.peers.len();
                    self.leader_hint = Some(self.peers[pending.target_index]);
                }
                self.schedule_retry(pending, 1, rng)
            }
            ClientReply::Retryable | ClientReply::Timeout => {
                pending.target_index = (pending.target_index + 1) % self.peers.len();
                self.leader_hint = Some(self.peers[pending.target_index]);
                let base_backoff = 1u64
                    .checked_shl(pending.attempts.min(4) as u32)
                    .unwrap_or(self.max_backoff_ticks)
                    .min(self.max_backoff_ticks);
                self.schedule_retry(pending, base_backoff, rng)
            }
        }
    }

    fn schedule_retry(
        &mut self,
        mut pending: PendingRequest,
        base_backoff: u64,
        rng: &mut DeterministicRng,
    ) -> ClientStep {
        pending.attempts = pending.attempts.saturating_add(1);
        let target = self.peers[pending.target_index];
        let jitter = rng.next_u64_range_inclusive(0, base_backoff).unwrap_or(0);
        let backoff_ticks = base_backoff.saturating_add(jitter).max(1);
        let bytes = pending.bytes.clone();

        self.history.push(ClientAttempt {
            request_sequence: pending.request_sequence,
            target,
            attempt: pending.attempts,
            reply: None,
        });
        self.pending = Some(pending);

        ClientStep::Retry {
            target,
            bytes,
            backoff_ticks,
        }
    }
}
