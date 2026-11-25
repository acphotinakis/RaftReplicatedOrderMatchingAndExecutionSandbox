//! Replicated, ordered client session rows.
use super::{book::BookResult, validation::ApplyError};
use std::collections::BTreeMap;
/// Last executed request and its exact original result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    /// Last executed sequence.
    pub sequence: u64,
    /// SHA-256 of its canonical request envelope.
    pub payload_digest: [u8; 32],
    /// Cached original result, including all fill details or rejection.
    pub outcome: Result<BookResult, ApplyError>,
}
/// Session table ordered by client id.
pub type Sessions = BTreeMap<u64, Session>;
/// Response to a committed request, with duplicate indication even for rejections.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplyResponse {
    /// True only when the cached original result was returned.
    pub duplicate: bool,
    /// Original execution result or deterministic sequence rejection.
    pub outcome: Result<BookResult, ApplyError>,
}
