//! Deterministic application rejection reasons.
use super::book::BookError;
use crate::common::CommandError;
use thiserror::Error;
/// Rejection leaves the application state unchanged.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ApplyError {
    /// Canonical command failed stateless validation.
    #[error(transparent)]
    Invalid(#[from] CommandError),
    /// Book transition failed.
    #[error(transparent)]
    Book(#[from] BookError),
    /// Genesis has not been committed.
    #[error("not initialized")]
    NotInitialized,
    /// Genesis was already applied.
    #[error("already initialized")]
    AlreadyInitialized,
    /// Account is not declared or is reserved for external liquidity.
    #[error("unknown client account")]
    UnknownAccount,
    /// Only the configured publisher can submit market events.
    #[error("unauthorized market publisher")]
    Unauthorized,
    /// Trace positions must advance.
    #[error("market sequence regression")]
    MarketSequenceRegression,
    /// Insufficient unreserved cash.
    #[error("insufficient cash")]
    InsufficientCash,
    /// Insufficient unreserved shares.
    #[error("insufficient position")]
    InsufficientPosition,
    /// The configured economic limit was exceeded.
    #[error("configured order limit exceeded")]
    Bound,
    /// Arithmetic or invariant checking failed.
    #[error("arithmetic overflow or invalid portfolio invariant")]
    Arithmetic,
    /// The committed position is invalid or reused.
    #[error("invalid log index")]
    InvalidIndex,
}
