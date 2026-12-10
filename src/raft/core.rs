//! Pure transition contracts. Election and replication algorithms belong to m03.
//!
//! This module defines the frozen pure interfaces shared by consensus
//! implementations:
//! 
//! - [`RaftCore`] - Pure step interface consumed by the effect coordinator
//! - [`Input`] - Logical inputs to a single owner
//! - [`CoreStatus`] - Read-only safety metadata
//! - [`State`] - Volatile node role
//! - [`LogEntry`] - One-based replicated log metadata
//! - [`HardState`] - Persistent term and vote
//! - [`RaftConfig`] - Core initialization parameters
//! - [`EntryKind`] - Opaque command or internal no-op

use super::{PersistToken, Ready, rpc::Message};
use crate::common::Outcome;

/// Volatile node role.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// Passive replica.
    Follower,
    /// Election participant.
    Candidate,
    /// Current leader.
    Leader,
}

/// Opaque canonical command or internal no-op.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EntryKind {
    /// Internal leadership barrier, with no application payload.
    Noop,
    /// Canonical envelope bytes, replicated without re-encoding.
    Command(Vec<u8>),
}

/// One-based log metadata; no physical sentinel entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogEntry {
    /// Log position.
    pub index: u64,
    /// Creation term.
    pub term: u64,
    /// Opaque entry body.
    pub kind: EntryKind,
}

/// Persistent term and vote.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HardState {
    /// Highest observed term.
    pub current_term: u64,
    /// Vote in this term.
    pub voted_for: Option<u64>,
}

/// Core initialization; randomness is explicitly seeded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RaftConfig {
    /// Fixed member identity.
    pub node_id: u64,
    /// Seed for common::rng::DeterministicRng.
    pub rng_seed: u64,
}

/// Read-only safety metadata used to validate delivery and client replies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CoreStatus {
    /// Current role.
    pub role: State,
    /// Current term.
    pub term: u64,
    /// Highest committed index.
    pub commit_index: u64,
    /// Term of the current majority-synchronized commitment barrier, if any.
    pub commit_term: Option<u64>,
}

/// Inputs to a single logical owner. Ordinary inputs queue during persistence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input {
    /// Advance logical time by one tick.
    Tick,
    /// Receive pure RPC data (no wire framing).
    Receive {
        /// Transport-authenticated member identity.
        from: u64,
        /// Message metadata and body.
        message: Message,
    },
    /// Propose canonical bytes; the envelope contains the client idempotency key.
    Propose {
        /// Canonical request envelope.
        bytes: Vec<u8>,
        /// Opaque local reply correlation handle.
        reply_to: u64,
    },
    /// Successful synchronization of the entire ordered persistence batch.
    PersistCompleted(PersistToken),
    /// Completion of exactly the outstanding application delivery.
    Applied {
        /// Delivered log index.
        index: u64,
        /// Application-produced result.
        outcome: Outcome,
    },
    /// Storage failure; permanently halt this owner and release no effects.
    PersistFailed(PersistToken),
}


/// Pure step interface implemented by consensus cores and deterministic fixtures.
///
/// Implementations must not perform I/O. All externally visible actions are
/// expressed through the returned [`Ready`].
///
/// Persist tokens must increase strictly within an incarnation. Ready.apply must
/// be contiguous and committed; status must reflect transitions immediately.
/// The coordinator validates completions before forwarding them here. Restarts
/// construct a fresh owner and replay the committed prefix from index one.
pub trait RaftCore {
    /// Advances deterministic in-memory state by one input and returns its effects.
    ///
    /// Consumes `input`, mutates volatile state (and pending persistent state),
    /// and returns a [`Ready`] describing the ordered effects the owner must
    /// execute.
    fn step(&mut self, input: Input) -> Ready;
    /// Observes leadership and commitment without I/O.
    ///
    /// Returns a [`CoreStatus`] snapshot reflecting the current in-memory state.
    fn status(&self) -> CoreStatus;
    /// Whether a safety invariant or counter failure requires the owner to halt.
    ///
    /// Returns `true` once the core has entered a fail-stop state; the owner
    /// must not submit further inputs or execute further effects. Defaults to
    /// `false`.
    fn failed(&self) -> bool {
        false
    }
}