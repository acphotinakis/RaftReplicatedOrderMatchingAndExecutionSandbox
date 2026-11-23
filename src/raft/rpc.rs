//! Pure RPC metadata only. Wire encoding and transport are deferred to m06.

use super::core::LogEntry;

/// Request identity plus exact covered log range (heartbeat: prev == last).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Correlation {
    /// Monotonic per-peer request identity within the sender incarnation.
    pub request_id: u64,
    /// Prefix index preceding the transmitted entries.
    pub prev_log_index: u64,
    /// Last transmitted index, or prev_log_index for a heartbeat.
    pub last_log_index: u64,
}

/// Typed RPC body; envelope supplies term and sender identity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rpc {
    /// Election request.
    RequestVote {
        /// Candidate's final index.
        last_log_index: u64,
        /// Candidate's final term.
        last_log_term: u64,
    },
    /// Vote response echoing the request id.
    VoteResponse {
        /// Original request identity.
        request_id: u64,
        /// Whether this member voted for the candidate.
        granted: bool,
    },
    /// Replication request, including empty heartbeats.
    AppendEntries {
        /// Exact request/range identity echoed by the response.
        correlation: Correlation,
        /// Term of the preceding entry.
        prev_log_term: u64,
        /// Contiguous entries after the preceding index.
        entries: Vec<LogEntry>,
        /// Leader's known committed index.
        leader_commit: u64,
    },
    /// Replication response. Consumers match the full correlation before updating progress.
    AppendResponse {
        /// Echo of the request identity and range.
        correlation: Correlation,
        /// Whether the full range matched.
        success: bool,
        /// Verified index on success.
        match_index: u64,
        /// Follower backtracking hint on failure.
        last_log_index: u64,
    },
}

/// Message metadata independent of any on-wire representation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    /// Highest term known by sender.
    pub term: u64,
    /// Sender member id.
    pub from: u64,
    /// Request identity (responses echo their triggering request).
    pub request_id: u64,
    /// Typed body.
    pub rpc: Rpc,
}
