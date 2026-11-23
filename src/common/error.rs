//! Typed errors for the shared contract layer: canonical command encoding
//! (m00-t02), bounded price/quantity constructors, and digest records.
//!
//! Every variant is deterministic by construction: it carries only decoded
//! values and byte offsets, never pointers, addresses, or host-specific text.
//! `apply` reuses these errors as its rejection reasons so that one invalid
//! input maps to the same outcome on every replica (execution-model §5.1).

use thiserror::Error;

/// Errors produced by canonical encode/decode and bounded-type constructors.
#[derive(Debug, Clone, Error, PartialEq, Eq)]
pub enum CommandError {
    /// Decoded envelope carries a schema version that is not supported.
    #[error("unsupported schema version {0} (supported: 1)")]
    UnsupportedSchema(u16),

    /// One-byte command tag that no v1 `Command` variant claims.
    #[error("unknown command tag 0x{0:02X} at byte offset {1}")]
    UnknownCommandTag(u8, usize),

    /// One-byte market-event body tag outside {Quote = 0x01, Trade = 0x02}.
    #[error("unknown market event body tag 0x{0:02X}")]
    UnknownEventBodyTag(u8),

    /// A declared field or sequence runs past the end of the buffer.
    #[error("truncated payload at byte offset {offset}: needed {needed} bytes, have {remaining}")]
    Truncated {
        /// Offset in the input where the shortage was detected.
        offset: usize,
        /// Number of bytes this field or sequence requires.
        needed: usize,
        /// Bytes still available from `offset` to the end of the input.
        remaining: usize,
    },

    /// Non-empty trailing bytes after a structurally complete encoding.
    #[error("trailing bytes after payload end: {0}")]
    TrailingBytes(usize),

    /// Genesis account count exceeds [`super::types::MAX_GENESIS_ACCOUNTS`].
    #[error("genesis accounts length {0} exceeds configured bound {1}")]
    GenesisAccountsLengthExceeded(u32, u32),

    /// Genesis instrument byte string longer than the 32-byte bound.
    #[error("genesis instrument length {0} exceeds bound {1}")]
    InstrumentTooLong(u32, u32),

    /// Genesis `price_scale_exp` differs from the accepted MVP value `-4`
    /// (one tick = 0.0001 USD) or is outside a representable decimal scale.
    #[error("genesis price_scale_exp {0} is not the accepted scale -4")]
    InvalidPriceScale(i8),

    /// A Genesis payload declares the same `client_id` twice; duplicates
    /// would make apply non-deterministic because the session table keys on
    /// `client_id` (frozen v1 schema, §2).
    #[error("genesis declares duplicate client id")]
    InvalidGenesisAccounts,

    /// Equal `(client_id, request_sequence)` offered twice with *different*
    /// canonical payloads (execution-model §4, row 3). The rejection is not
    /// cached: the session keeps the digest and outcome of the first
    /// submission, so the next same-key request is judged against it.
    #[error(
        "key conflict: (client {client_id}, sequence {request_sequence}) was already committed with a different canonical payload"
    )]
    KeyConflict {
        /// Owning client id of the colliding key.
        client_id: u64,
        /// The request sequence both payloads claimed.
        request_sequence: u64,
    },

    /// Order `qty` was zero or negative (stateless, §3.1).
    #[error("order quantity {0} must be positive")]
    NonPositiveQuantity(i64),

    /// Quote or Trade size was negative (stateless, §3.1).
    #[error("quote/trade size {0} must be non-negative")]
    NegativeSize(i64),

    /// A price was not strictly positive where the schema requires it.
    #[error("price {0} must be positive")]
    NonPositivePrice(i64),

    /// Quote has both sides present and `bid_px >= ask_px` (§3.1).
    #[error("crossed quote: bid {bid_px} must be below ask {ask_px}")]
    CrossedQuote {
        /// Best bid in ticks.
        bid_px: i64,
        /// Best ask in ticks.
        ask_px: i64,
    },

    /// A value leaves the configured bound window at a constructor call site.
    #[error("{kind} {value} outside [min = {min}, max = {max}] (bound id: {bound_id})")]
    OutOfBounds {
        /// Human-readable field name, e.g. `"limit_px"`.
        kind: &'static str,
        /// The offending value.
        value: i64,
        /// Inclusive lower bound of the window.
        min: i64,
        /// Inclusive upper bound of the window.
        max: i64,
        /// Stable identifier of the configured bound, e.g. `"max_price"`.
        bound_id: &'static str,
    },

    /// Checked arithmetic overflow while planning an effect (§3.2, §6).
    #[error("arithmetic overflow in {op}")]
    ArithmeticOverflow {
        /// Name of the planned operation, e.g. `"limit_px * qty"`.
        op: &'static str,
    },

    /// The request sequence is identical to the last processed request.
    /// This is a retry of the exact same command.
    #[error("duplicate last: offered sequence {0} is identical to committed")]
    DuplicateLast(u64),

    /// The sequence is missing a preceding number.
    #[error("sequence gap: offered {offered}, expected {expected}")]
    SequenceGap {
        /// The offered (rejected) sequence.
        offered: u64,
        /// The only legal next sequence.
        expected: u64,
    },

    /// The sequence is older than the current state.
    #[error("stale sequence {offered} below committed {committed}")]
    StaleSequence {
        /// The offered (rejected) sequence.
        offered: u64,
        /// The highest committed sequence.
        committed: u64,
    },

    /// The request sequence exceeds the maximum allowed value (i64 overflow or range).
    #[error("sequence exhaustion: cannot advance past {0}")]
    SequenceExhausted(u64),

    /// A zero-prefix record has nonempty state, term, hash chain or components.
    #[error("digest record at index 0 must describe the empty state prefix")]
    InvalidEmptyPrefix,

    /// A digest record declares the same component name more than once.
    #[error("duplicate digest component name")]
    DuplicateDigestComponent,

    /// A frozen outcome field uses an unknown numeric tag.
    #[error("unknown outcome tag {tag} at byte offset {offset}")]
    UnknownOutcomeTag {
        /// Byte value outside the frozen field's tag set.
        tag: u8,
        /// Offset of the invalid tag.
        offset: usize,
    },

    /// An outcome combines stages/results/duplicate flags inconsistently.
    #[error("invalid outcome stage, result or duplicate combination")]
    InvalidOutcomeRecord,
}

/// Errors produced by canonical encode/decode.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum CodecError {
    /// The decoded envelope carries a schema version that is not supported.
    #[error("unsupported schema version {0} (supported: 1)")]
    UnsupportedSchema(u16),

    /// One-byte command tag that no v1 `Command` variant claims.
    #[error("unknown command tag 0x{0:02X} at byte offset {1}")]
    UnknownCommandTag(u8, usize),

    /// One-byte market-event body tag outside {Quote = 0x01, Trade = 0x02}.
    #[error("unknown market event body tag 0x{0:02X}")]
    UnknownEventBodyTag(u8),

    /// A declared field or sequence runs past the end of the buffer.
    #[error("truncated payload at byte offset {offset}: needed {needed} bytes, have {remaining}")]
    Truncated {
        /// Offset in the input where the shortage was detected.
        offset: usize,
        /// Number of bytes this field or sequence requires.
        needed: usize,
        /// Bytes still available from `offset` to the end of the input.
        remaining: usize,
    },

    /// Non-empty trailing bytes after a structurally complete encoding.
    #[error("trailing bytes after payload end: {0}")]
    TrailingBytes(usize),

    /// The decoded payload fails a canonical round-trip check.
    #[error("canonical round-trip failed")]
    CanonicalRoundTripFailed,

    /// The payload does not match the expected golden byte vector.
    #[error("golden vector mismatch")]
    GoldenVectorMismatch,
}

/** Composite error of the execution core: a domain rejection or a codec
//! failure, both deterministically decodable from the request bytes. */
#[derive(Debug, Error, PartialEq, Eq)]
pub enum ExecutionError {
    /// A domain error originating from the execution engine.
    #[error("domain: {0}")]
    Domain(#[source] CommandError),
    /// A codec error during command/outcome parsing.
    #[error("codec: {0}")]
    Codec(#[source] CodecError),
}

/// Represents the result of applying a command to the state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// The command was successfully applied and the new state is committed.
    Success,
    /// The command was rejected due to a logic violation.
    Rejected(CommandError),
}
