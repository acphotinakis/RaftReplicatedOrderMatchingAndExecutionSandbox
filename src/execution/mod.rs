//! Deterministic order-matching and portfolio state machine (stubs for
//! `faults`, `metrics`, `validation` land in m02/m04).

/// Deterministic price-time matching book.
pub mod book;
pub mod command;

pub use crate::common::error::Outcome;
pub use command::{
    Command, DedupeDecision, MAX_REQUEST_SEQUENCE, OutcomeRecord, OutcomeResult, OutcomeStage,
    RejectionReason, SessionState, dedupe_decision, rejection_for_decision,
};
