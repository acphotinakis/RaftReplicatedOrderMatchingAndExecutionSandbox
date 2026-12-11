//! Versioned canonical command codec for the replicated execution core.
//!
//! # Frozen v1 byte schema (frozen 2026-11-18 by shared-contract; ADR 0001 row 3)
//!
//! All integers are **fixed-width big-endian**. Enum tags and booleans are one
//! byte. Byte strings carry a `u32` length prefix. Every field is always
//! present, in schema order (§9.1). Sequence: `u32` count followed by its
//! elements in the defined order.
//!
//! ## `Request` envelope
//!
//! | field | width |
//! |---|---|
//! | `schema_version: u16` (must equal 1) | 2 |
//! | `client_id: u64` | 8 |
//! | `request_sequence: u64` | 8 |
//! | `command_tag: u8` | 1 |
//! | command body | per tables below |
//!
//! ## Command tags
//!
//! | tag | variant |
//! |---|---|
//! | `0x01` | `Genesis` |
//! | `0x02` | `MarketEvent` |
//! | `0x03` | `SubmitOrder` |
//!
//! Any other tag decodes to `CommandError::UnknownCommandTag`. `CancelOrder`
//! is deferred (§12) and gets no v1 tag: it ships with a schema bump.
//!
//! ## `Genesis` body
//!
//! | field | width |
//! |---|---|
//! | `instrument: bytes` (u32 length prefix, ≤ 32 bytes) | 4 + n |
//! | `price_scale_exp: i8` (must equal -4) | 1 |
//! | `accounts_count: u32` (≤ 64), then `client_id: u64`, `cash: i64`, `position: i64` per account | 4 + 24·n |
//! | `market_publisher: u64` | 8 |
//! | `external_account: u64` | 8 |
//! | `max_price: i64` (> 0, ≤ 1e12 ticks) | 8 |
//! | `max_quantity: i64` (> 0, ≤ 1e12 lots) | 8 |
//!
//! Genesis accounts encode in the *defined* (submitted) order; duplicate
//! client ids are rejected by the decoder because the session table keys on
//! them and duplicates would make apply non-deterministic.
//!
//! ## `MarketEvent` body
//!
//! | field | width |
//! |---|---|
//! | `trace_seq: u64` | 8 |
//! | `event_ts_ns: i64` (data only, never orders) | 8 |
//! | `body_tag: u8` — Quote = `0x01`, Trade = `0x02` | 1 |
//! | Quote: `bid_px: i64`, `bid_qty: i64`, `ask_px: i64`, `ask_qty: i64` (a side with qty 0 is absent; both 0 clears liquidity) | 32 |
//! | Trade: `px: i64`, `qty: i64` | 16 |
//!
//! ## `SubmitOrder` body
//!
//! | field | width |
//! |---|---|
//! | `side: u8` — Buy = `0x01`, Sell = `0x02` | 1 |
//! | `limit_px: i64` (> 0) | 8 |
//! | `qty: i64` (> 0) | 8 |
//!
//! # Deduplication and outcome records (§4)
//!
//! The session table maps `client_id -> { last_seq, payload_digest, outcome }`
//! with `payload_digest = SHA-256(request bytes)` (plain hash over the whole
//! encoded envelope). `dedupe_decision` implements §4's five-row table in
//! pure logic; it consumes no state — the caller owns the session table.
//! Same-key/different-payload (`KeyConflict`) and sequence failures are
//! *not* cacheable: [`OutcomeRecord::is_cacheable`] encodes exactly which
//! outcomes may be stored as a session's cached outcome.
//!
//! ## Outcome status record (v1)
//!
//! `OutcomeRecord` is a canonical status/key record, not an execution fill
//! record or a transport reply. Its schema is `version:u16, client_id:u64,
//! request_sequence:u64, stage:u8, duplicate:u8, result:u8`, followed by one
//! reason byte only for Rejected. Stage tags: Admission=1, Apply=2; duplicate
//! is exactly 0 or 1; result tags: Accepted=1, Rejected=2. Rejection reason
//! tags are fixed by [`RejectionReason`]. KeyConflict's client and sequence
//! are the record key, not duplicated in the body. Diagnostic strings are
//! never encoded. The existing internal [`crate::common::Outcome`] carries
//! detailed local errors; there is deliberately no lossy implicit conversion
//! between it and this reason-only status contract. Fill/result expansion
//! requires an explicit schema extension, not a change to these v1 bytes.
//!
//! The digest `D_state` is not computed here (it needs live book state);
//! [`crate::common::types::canonical_digest`] provides the §9.1 primitive and
//! every consumer must use it so labels, version placement and byte order can
//! never diverge between milestones.

use crate::common::error::CommandError;
use crate::common::types::{
    GENESIS_MAX_PRICE_CAP, GENESIS_MAX_QUANTITY_CAP, MAX_GENESIS_ACCOUNTS, MAX_INSTRUMENT_LEN,
    MAX_PRICE_TICKS, MAX_QUANTITY_LOTS, MIN_POSITIVE_TICKS, PRICE_SCALE_EXP,
};

/// Schema version this codec accepts. Every `Request` carries it as the first
/// two bytes; anything else is `CommandError::UnsupportedSchema`.
pub const SCHEMA_VERSION: u16 = 1;

// --- command tags (frozen) -------------------------------------------------
const TAG_GENESIS: u8 = 0x01;
const TAG_MARKET_EVENT: u8 = 0x02;
const TAG_SUBMIT_ORDER: u8 = 0x03;

/// Market-event body tags.
pub const BODY_TAG_QUOTE: u8 = 0x01;
/// Market-event body tag for `Trade`.
pub const BODY_TAG_TRADE: u8 = 0x02;

/// Order side tags (also used by outcomes' fill records).
pub const SIDE_BUY: u8 = 0x01;
/// Sell side tag.
pub const SIDE_SELL: u8 = 0x02;

// --- outcome record tags (frozen) -------------------------------------------
const STAGE_ADMISSION: u8 = 0x01;
const STAGE_APPLY: u8 = 0x02;
const RESULT_ACCEPTED: u8 = 0x01;
const RESULT_REJECTED: u8 = 0x02;
const REJ_MALFORMED: u8 = 0x01;
const REJ_UNSUPPORTED_SCHEMA: u8 = 0x02;
const REJ_INVALID_QUANTITY: u8 = 0x03;
const REJ_INVALID_PRICE: u8 = 0x04;
const REJ_CROSSED_QUOTE: u8 = 0x05;
const REJ_NOT_INITIALIZED: u8 = 0x06;
const REJ_ALREADY_INITIALIZED: u8 = 0x07;
const REJ_UNKNOWN_ACCOUNT: u8 = 0x08;
const REJ_UNAUTHORIZED: u8 = 0x09;
const REJ_INSUFFICIENT_CASH: u8 = 0x0A;
const REJ_INSUFFICIENT_POSITION: u8 = 0x0B;
const REJ_MARKET_SEQUENCE_REGRESSION: u8 = 0x0C;
const REJ_ARITHMETIC_OVERFLOW: u8 = 0x0D;
const REJ_KEY_CONFLICT: u8 = 0x0E;
const REJ_STALE_SEQUENCE: u8 = 0x0F;
const REJ_SEQUENCE_GAP: u8 = 0x10;
const REJ_SEQUENCE_EXHAUSTED: u8 = 0x11;

/// Stage at which a definitive status was produced (execution-model §10.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum OutcomeStage {
    /// Admission rejects only; these never consume a session sequence.
    Admission = STAGE_ADMISSION,
    /// A committed application result or deduplication response.
    Apply = STAGE_APPLY,
}

/// Frozen v1 reason tags. Detailed local diagnostics are not digest input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum RejectionReason {
    /// Invalid payload framing or tags (0x01).
    Malformed = REJ_MALFORMED,
    /// Unsupported payload schema (0x02).
    UnsupportedSchema = REJ_UNSUPPORTED_SCHEMA,
    /// Invalid lots (0x03).
    InvalidQuantity = REJ_INVALID_QUANTITY,
    /// Invalid ticks (0x04).
    InvalidPrice = REJ_INVALID_PRICE,
    /// Both present quote sides cross (0x05).
    CrossedQuote = REJ_CROSSED_QUOTE,
    /// Genesis has not been applied (0x06).
    NotInitialized = REJ_NOT_INITIALIZED,
    /// Genesis already exists (0x07).
    AlreadyInitialized = REJ_ALREADY_INITIALIZED,
    /// Undeclared client account (0x08).
    UnknownAccount = REJ_UNKNOWN_ACCOUNT,
    /// Wrong publisher/account (0x09).
    Unauthorized = REJ_UNAUTHORIZED,
    /// Insufficient unreserved cash (0x0a).
    InsufficientCash = REJ_INSUFFICIENT_CASH,
    /// Insufficient unreserved position (0x0b).
    InsufficientPosition = REJ_INSUFFICIENT_POSITION,
    /// Non-increasing market sequence (0x0c).
    MarketSequenceRegression = REJ_MARKET_SEQUENCE_REGRESSION,
    /// Checked economic arithmetic failed (0x0d).
    ArithmeticOverflow = REJ_ARITHMETIC_OVERFLOW,
    /// Record key already has different canonical bytes (0x0e).
    KeyConflict = REJ_KEY_CONFLICT,
    /// Offered sequence is older than the session (0x0f).
    StaleSequence = REJ_STALE_SEQUENCE,
    /// Offered sequence skips the next legal value (0x10).
    SequenceGap = REJ_SEQUENCE_GAP,
    /// No next sequence can be represented within the frozen bound (0x11).
    SequenceExhausted = REJ_SEQUENCE_EXHAUSTED,
}

impl RejectionReason {
    fn decode(tag: u8, offset: usize) -> Result<Self, CommandError> {
        match tag {
            REJ_MALFORMED => Ok(Self::Malformed),
            REJ_UNSUPPORTED_SCHEMA => Ok(Self::UnsupportedSchema),
            REJ_INVALID_QUANTITY => Ok(Self::InvalidQuantity),
            REJ_INVALID_PRICE => Ok(Self::InvalidPrice),
            REJ_CROSSED_QUOTE => Ok(Self::CrossedQuote),
            REJ_NOT_INITIALIZED => Ok(Self::NotInitialized),
            REJ_ALREADY_INITIALIZED => Ok(Self::AlreadyInitialized),
            REJ_UNKNOWN_ACCOUNT => Ok(Self::UnknownAccount),
            REJ_UNAUTHORIZED => Ok(Self::Unauthorized),
            REJ_INSUFFICIENT_CASH => Ok(Self::InsufficientCash),
            REJ_INSUFFICIENT_POSITION => Ok(Self::InsufficientPosition),
            REJ_MARKET_SEQUENCE_REGRESSION => Ok(Self::MarketSequenceRegression),
            REJ_ARITHMETIC_OVERFLOW => Ok(Self::ArithmeticOverflow),
            REJ_KEY_CONFLICT => Ok(Self::KeyConflict),
            REJ_STALE_SEQUENCE => Ok(Self::StaleSequence),
            REJ_SEQUENCE_GAP => Ok(Self::SequenceGap),
            REJ_SEQUENCE_EXHAUSTED => Ok(Self::SequenceExhausted),
            _ => Err(CommandError::UnknownOutcomeTag { tag, offset }),
        }
    }

    fn is_sequence_rejection(self) -> bool {
        matches!(
            self,
            Self::KeyConflict | Self::StaleSequence | Self::SequenceGap | Self::SequenceExhausted
        )
    }
}

/// Canonical status payload; execution fills remain separate domain data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutcomeResult {
    /// Successfully executed request.
    Accepted,
    /// Deterministic reason for rejection.
    Rejected(RejectionReason),
}

/// Version-one canonical status record. Constructed and decoded with validation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OutcomeRecord {
    /// Owning client, also the KeyConflict client when that reason is present.
    pub client_id: u64,
    /// Offered request sequence, also the conflicting sequence for KeyConflict.
    pub request_sequence: u64,
    /// Admission versus committed application stage.
    pub stage: OutcomeStage,
    /// Whether this response replays a previously cached application result.
    pub duplicate: bool,
    /// Frozen reason/status, without incidental diagnostic text.
    pub result: OutcomeResult,
}

impl OutcomeRecord {
    /// Construct a consistent outcome; admission cannot accept or replay a result.
    pub fn new(
        client_id: u64,
        request_sequence: u64,
        stage: OutcomeStage,
        duplicate: bool,
        result: OutcomeResult,
    ) -> Result<Self, CommandError> {
        let record = Self {
            client_id,
            request_sequence,
            stage,
            duplicate,
            result,
        };
        record.validate()?;
        Ok(record)
    }

    fn validate(&self) -> Result<(), CommandError> {
        let sequence_rejection = matches!(self.result, OutcomeResult::Rejected(reason) if reason.is_sequence_rejection());
        if (self.stage == OutcomeStage::Admission
            && (self.duplicate || self.result == OutcomeResult::Accepted))
            || (self.duplicate && sequence_rejection)
            || (self.stage == OutcomeStage::Apply
                && !sequence_rejection
                && self.request_sequence > MAX_REQUEST_SEQUENCE)
        {
            return Err(CommandError::InvalidOutcomeRecord);
        }
        Ok(())
    }

    /// True only for a new apply-stage execution result, including executed
    /// validation rejections. Admission, replay and key/sequence failures never
    /// replace the session cache (execution-model §4).
    pub fn is_cacheable(&self) -> bool {
        self.validate().is_ok()
            && self.stage == OutcomeStage::Apply
            && !self.duplicate
            && !matches!(self.result, OutcomeResult::Rejected(reason) if reason.is_sequence_rejection())
    }

    /// Encode the exact v1 schema, rejecting inconsistent public field mutations.
    pub fn encode(&self) -> Result<Vec<u8>, CommandError> {
        self.validate()?;
        let mut out = Vec::with_capacity(22);
        out.extend_from_slice(&SCHEMA_VERSION.to_be_bytes());
        write_u64(&mut out, self.client_id);
        write_u64(&mut out, self.request_sequence);
        out.push(self.stage as u8);
        out.push(u8::from(self.duplicate));
        match self.result {
            OutcomeResult::Accepted => out.push(RESULT_ACCEPTED),
            OutcomeResult::Rejected(reason) => {
                out.push(RESULT_REJECTED);
                out.push(reason as u8);
            }
        }
        Ok(out)
    }

    /// Decode bounded fixed-width bytes; unknown tags and trailing bytes fail.
    pub fn decode(bytes: &[u8]) -> Result<Self, CommandError> {
        let (version, off) = rd_u16(bytes, 0)?;
        if version != SCHEMA_VERSION {
            return Err(CommandError::UnsupportedSchema(version));
        }
        let (client_id, off) = rd_u64(bytes, off)?;
        let (request_sequence, off) = rd_u64(bytes, off)?;
        let (stage, off) = rd_u8(bytes, off)?;
        let stage = match stage {
            STAGE_ADMISSION => OutcomeStage::Admission,
            STAGE_APPLY => OutcomeStage::Apply,
            tag => {
                return Err(CommandError::UnknownOutcomeTag {
                    tag,
                    offset: off - 1,
                });
            }
        };
        let (duplicate, off) = rd_u8(bytes, off)?;
        let duplicate = match duplicate {
            0 => false,
            1 => true,
            tag => {
                return Err(CommandError::UnknownOutcomeTag {
                    tag,
                    offset: off - 1,
                });
            }
        };
        let (result, off) = rd_u8(bytes, off)?;
        let (result, consumed) = match result {
            RESULT_ACCEPTED => (OutcomeResult::Accepted, off),
            RESULT_REJECTED => {
                let (reason, next) = rd_u8(bytes, off)?;
                (
                    OutcomeResult::Rejected(RejectionReason::decode(reason, off)?),
                    next,
                )
            }
            tag => {
                return Err(CommandError::UnknownOutcomeTag {
                    tag,
                    offset: off - 1,
                });
            }
        };
        if consumed != bytes.len() {
            return Err(CommandError::TrailingBytes(bytes.len() - consumed));
        }
        Self::new(client_id, request_sequence, stage, duplicate, result)
    }
}

/// One order in the book or an aggressor (§5.2, §8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OrderId {
    /// Log index of the entry that placed (or last rest) the order.
    pub log_index: u64,
    /// Ordinal within the entry: 0 for client orders and external bids,
    /// 1 for external asks.
    pub ordinal: u32,
}

/// One deterministic fill (§5.4, §8).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fill {
    /// `FillId = (index, k)` of the aggressor entry that produced this fill.
    pub index: u64,
    /// Zero-based fill ordinal within that apply step.
    pub ordinal: u32,
    /// Buyer order id.
    pub buy_order: OrderId,
    /// Seller order id.
    pub sell_order: OrderId,
    /// Execution price in ticks (the resting order's limit).
    pub px: i64,
    /// Filled size in lots.
    pub qty: i64,
}

/// Genesis account declaration (§2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GenesisAccount {
    /// Client id owning this balance.
    pub client_id: u64,
    /// Starting cash in ticks ($100,000 = 1_000_000_000 at scale -4).
    pub cash: i64,
    /// Starting position in lots (may be negative? No: client accounts start
    /// from Genesis only and cannot short; negative starts are rejected by
    /// stateless validation of the portfolio window).
    pub position: i64,
}

/// `Genesis` command payload (§2). Must be the first applied command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Genesis {
    /// Instrument name bytes (e.g. b"SPY"), ≤ 32 bytes.
    pub instrument: Vec<u8>,
    /// Decimal price scale; must equal -4 in v1.
    pub price_scale_exp: i8,
    /// Initial account balances in defined order.
    pub accounts: Vec<GenesisAccount>,
    /// Only client allowed to send `MarketEvent` (§3.2).
    pub market_publisher: u64,
    /// Counterparty for external market liquidity; starts zero, unconstrained.
    pub external_account: u64,
    /// Genesis-configured max order price in ticks (stateful bound, §3.2).
    pub max_price: i64,
    /// Genesis-configured max order size in lots (stateful bound, §3.2).
    pub max_quantity: i64,
}

/// Market quote snapshot: a side with `*_qty == 0` is absent; both zero
/// clears external liquidity (§2, §5.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Quote {
    /// Best bid in ticks (ignored when `bid_qty == 0`).
    pub bid_px: i64,
    /// Bid size in lots; 0 = side absent.
    pub bid_qty: i64,
    /// Best ask in ticks (ignored when `ask_qty == 0`).
    pub ask_px: i64,
    /// Ask size in lots; 0 = side absent.
    pub ask_qty: i64,
}

/// Last-trade reference update; never matches in the MVP (§5.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Trade {
    /// Trade price in ticks (reference data only).
    pub px: i64,
    /// Trade size in lots (reference data only).
    pub qty: i64,
}

/// Body of a `MarketEvent` command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarketEventBody {
    /// Quote side update that acts as external aggressor liquidity.
    Quote(Quote),
    /// Last-trade reference update only.
    Trade(Trade),
}

/// `MarketEvent` command payload (§2). Sent only by `market_publisher`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarketEvent {
    /// Strictly increasing trace position; a regression is rejected in apply.
    pub trace_seq: u64,
    /// Trace timestamp in ns. Data only — never drives ordering (§5.1).
    pub event_ts_ns: i64,
    /// Quote or trade body.
    pub body: MarketEventBody,
}

/// Order side; tags Buy = `0x01`, Sell = `0x02`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// Buy limit (GTC).
    Buy,
    /// Sell limit (GTC), no short selling (§3.2).
    Sell,
}

/// `SubmitOrder` command payload: a GTC limit order (§2, D-11).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SubmitOrder {
    /// Aggressor side.
    pub side: Side,
    /// Limit price in ticks; must be > 0 and ≤ Genesis `max_price`.
    pub limit_px: i64,
    /// Size in lots; must be > 0 and ≤ Genesis `max_quantity`.
    pub qty: i64,
}

/// The command payload of one request. v1 tags: Genesis = `0x01`,
/// MarketEvent = `0x02`, SubmitOrder = `0x03`. `CancelOrder` is deferred and
/// carries no v1 tag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// First-applied initialization command (§2).
    Genesis(Genesis),
    /// External market liquidity or reference update (§2, §5.3).
    MarketEvent(MarketEvent),
    /// Client GTC limit order (§2, D-11).
    SubmitOrder(SubmitOrder),
}

/// One client request envelope (§2). The encoded byte sequence *is* the
/// idempotent payload: retries must send these exact bytes (§4, D-09), and
/// `payload_digest = SHA-256(bytes)` is computed by apply, never re-derived
/// from fields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    /// Must equal [`SCHEMA_VERSION`] (1) for this codec to accept it.
    pub schema_version: u16,
    /// Owning client; pairs with `request_sequence` as the idempotency key.
    pub client_id: u64,
    /// Per-client strictly advancing sequence number (§4).
    pub request_sequence: u64,
    /// The command payload.
    pub command: Command,
}

impl Request {
    /// Builds an envelope and runs **stateless** validation (§3.1): version,
    /// tag range, positive order price/quantity, quote window checks. Fails
    /// with the same typed error a replica would produce in apply.
    pub fn new(
        schema_version: u16,
        client_id: u64,
        request_sequence: u64,
        command: Command,
    ) -> Result<Self, CommandError> {
        if schema_version != SCHEMA_VERSION {
            return Err(CommandError::UnsupportedSchema(schema_version));
        }
        // Enforce the bounded windows at construction time so no caller can
        // smuggle an out-of-window value into an otherwise valid envelope.
        match &command {
            Command::Genesis(g) => validate_genesis(g)?,
            Command::MarketEvent(m) => validate_market_event(m)?,
            Command::SubmitOrder(s) => validate_submit_order(s)?,
        }
        Ok(Self {
            schema_version,
            client_id,
            request_sequence,
            command,
        })
    }

    /// Encodes the envelope canonically (BE, fixed width, §9.1). The same
    /// logical request always yields byte-identical output, which is what
    /// makes byte-identical retries and `SHA-256(payload)` dedup work.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(19 + self.command.encoded_len());
        out.extend_from_slice(&self.schema_version.to_be_bytes());
        out.extend_from_slice(&self.client_id.to_be_bytes());
        out.extend_from_slice(&self.request_sequence.to_be_bytes());
        encode_command(&mut out, &self.command);
        out
    }

    /// Decodes and validates an envelope: unknown tags, truncated fields,
    /// trailing bytes and every §3.1 stateless check are rejected.
    pub fn decode(bytes: &[u8]) -> Result<Self, CommandError> {
        let (request, consumed) = Self::decode_inner(bytes)?;
        if consumed != bytes.len() {
            return Err(CommandError::TrailingBytes(bytes.len() - consumed));
        }
        Ok(request)
    }

    fn decode_inner(bytes: &[u8]) -> Result<(Self, usize), CommandError> {
        let (schema_version, off) = rd_u16(bytes, 0)?;
        if schema_version != SCHEMA_VERSION {
            return Err(CommandError::UnsupportedSchema(schema_version));
        }
        let (client_id, off) = rd_u64(bytes, off)?;
        let (request_sequence, off) = rd_u64(bytes, off)?;
        let (tag, off) = rd_u8(bytes, off)?;
        let (command, consumed) = decode_command(bytes, tag, off)?;
        Ok((
            Self {
                schema_version,
                client_id,
                request_sequence,
                command,
            },
            consumed,
        ))
    }

    /// Payload digest for replicated deduplication: `SHA-256` over the full
    /// encoded envelope (§4). Canonical bytes, so every replica computes the
    /// same 32 bytes from the log entry alone.
    pub fn payload_digest(&self) -> [u8; 32] {
        crate::common::types::sha256(&self.encode())
    }
}

impl Command {
    /// Number of body bytes this command contributes (used by callers that
    /// pre-size buffers). Excludes the one tag byte.
    pub fn encoded_len(&self) -> usize {
        match self {
            Self::Genesis(g) => 4 + g.instrument.len() + 1 + 4 + 24 * g.accounts.len() + 24,
            Self::MarketEvent(_m) => {
                16 + 1
                    + match self.body_kind_tag() {
                        BODY_TAG_QUOTE => 32,
                        _ => 16,
                    }
            }
            Self::SubmitOrder(_) => 17,
        }
    }

    fn body_kind_tag(&self) -> u8 {
        match self {
            Self::MarketEvent(m) => match m.body {
                MarketEventBody::Quote(_) => BODY_TAG_QUOTE,
                MarketEventBody::Trade(_) => BODY_TAG_TRADE,
            },
            _ => 0,
        }
    }
}

// --- replicated request deduplication (execution-model §4) ------------------

/// Upper bound of the per-client request sequence (§4): `i64::MAX` as a
/// `u64`. A session whose committed sequence has reached this value cannot
/// advance again; advancing further is `CommandError::SequenceExhausted`, a
/// typed no-wrap rejection (ADR 0001), never a silent u64 wrap.
pub const MAX_REQUEST_SEQUENCE: u64 = i64::MAX as u64;

/// A replicated session-table row: `client_id -> { last_seq, payload_digest,
/// outcome }` (execution-model §4). `last_seq = 0` means the client has no
/// committed request yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionState {
    /// Highest committed `request_sequence` for this client (0 = none).
    pub last_seq: u64,
    /// `SHA-256` of the canonical envelope that produced `last_seq` (§4).
    pub payload_digest: [u8; 32],
}

impl SessionState {
    /// The initial row for a client with no committed request.
    pub const INITIAL: Self = Self {
        last_seq: 0,
        payload_digest: [0u8; 32],
    };

    /// Computes the next legal sequence for this session with checked
    /// arithmetic. Reaching `last_seq == [`MAX_REQUEST_SEQUENCE`]` (or any
    /// wrap) is rejected with [`CommandError::SequenceExhausted`] — the
    /// sequence never wraps around to small values.
    pub fn next_sequence(&self) -> Result<u64, CommandError> {
        let next = self
            .last_seq
            .checked_add(1)
            .filter(|&n| n <= MAX_REQUEST_SEQUENCE)
            .ok_or(CommandError::SequenceExhausted(self.last_seq))?;
        Ok(next)
    }
}

/// Pure decision procedure for one request against one session row (§4's
/// five-row table). Consumes no mutable state: the caller owns the session
/// table and applies the decision (only row 1 mutates: it executes, then
/// stores the offered `(sequence, digest, outcome)`).
///
/// `offered_digest` must be `SHA-256` of the offered request's canonical
/// bytes ([`Request::payload_digest`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DedupeDecision {
    /// `offered == last_seq + 1`: execute the command, then record the
    /// session row.
    Execute,
    /// `offered == last_seq` and digests match: replay the cached outcome
    /// (`duplicate = true`). No economic mutation.
    DuplicateCached,
    /// `offered == last_seq` but digests differ: `Rejected(KeyConflict)`.
    /// No mutation and **not cached**: the stored digest stays the original,
    /// so a later identical retry of the first request still matches.
    RejectedKeyConflict,
    /// `offered < last_seq`: `Rejected(StaleSequence)`. Not cached.
    RejectedStaleSequence,
    /// `offered > last_seq + 1`: `Rejected(SequenceGap)` — or, when
    /// `last_seq` is already at [`MAX_REQUEST_SEQUENCE`] and there is no
    /// `last_seq + 1`, `Rejected(SequenceExhausted)`. Not cached.
    RejectedSequenceGap,
}

/// Maps a [`DedupeDecision`] rejection row to the exact `apply`-stage
/// [`CommandError`]. `Execute` and `DuplicateCached` resolve to `None`:
/// their outcomes come from execution or the cached copy, respectively.
pub fn rejection_for_decision(
    decision: DedupeDecision,
    client_id: u64,
    offered: u64,
    session: &SessionState,
) -> Option<CommandError> {
    match decision {
        DedupeDecision::Execute | DedupeDecision::DuplicateCached => None,
        DedupeDecision::RejectedKeyConflict => Some(CommandError::KeyConflict {
            client_id,
            request_sequence: offered,
        }),
        DedupeDecision::RejectedStaleSequence => Some(CommandError::StaleSequence {
            offered,
            committed: session.last_seq,
        }),
        DedupeDecision::RejectedSequenceGap => {
            if session.last_seq >= MAX_REQUEST_SEQUENCE {
                Some(CommandError::SequenceExhausted(session.last_seq))
            } else {
                Some(CommandError::SequenceGap {
                    offered,
                    expected: session.last_seq + 1,
                })
            }
        }
    }
}

/// Applies §4's table to one offered request. Pure: the caller records row
/// 1's `(sequence, digest, outcome)` itself after executing.
pub fn dedupe_decision(
    session: &SessionState,
    offered: u64,
    offered_digest: &[u8; 32],
) -> DedupeDecision {
    if offered == session.last_seq {
        return if *offered_digest == session.payload_digest {
            DedupeDecision::DuplicateCached
        } else {
            DedupeDecision::RejectedKeyConflict
        };
    }
    if offered < session.last_seq {
        return DedupeDecision::RejectedStaleSequence;
    }
    match session.next_sequence() {
        Ok(next) if offered == next => DedupeDecision::Execute,
        _ => DedupeDecision::RejectedSequenceGap,
    }
}

// --- command encode ---------------------------------------------------------

fn encode_command(out: &mut Vec<u8>, command: &Command) {
    match command {
        Command::Genesis(g) => {
            out.push(TAG_GENESIS);
            write_bytes(out, &g.instrument);
            out.push(g.price_scale_exp as u8);
            write_u32(out, g.accounts.len() as u32);
            for a in &g.accounts {
                write_u64(out, a.client_id);
                write_i64(out, a.cash);
                write_i64(out, a.position);
            }
            write_u64(out, g.market_publisher);
            write_u64(out, g.external_account);
            write_i64(out, g.max_price);
            write_i64(out, g.max_quantity);
        }
        Command::MarketEvent(m) => {
            out.push(TAG_MARKET_EVENT);
            write_u64(out, m.trace_seq);
            write_i64(out, m.event_ts_ns);
            match &m.body {
                MarketEventBody::Quote(q) => {
                    out.push(BODY_TAG_QUOTE);
                    write_i64(out, q.bid_px);
                    write_i64(out, q.bid_qty);
                    write_i64(out, q.ask_px);
                    write_i64(out, q.ask_qty);
                }
                MarketEventBody::Trade(t) => {
                    out.push(BODY_TAG_TRADE);
                    write_i64(out, t.px);
                    write_i64(out, t.qty);
                }
            }
        }
        Command::SubmitOrder(s) => {
            out.push(TAG_SUBMIT_ORDER);
            out.push(match s.side {
                Side::Buy => SIDE_BUY,
                Side::Sell => SIDE_SELL,
            });
            write_i64(out, s.limit_px);
            write_i64(out, s.qty);
        }
    }
}

// --- helper functions -------------------------------------------------------

fn write_u32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_be_bytes());
}

fn write_u64(out: &mut Vec<u8>, value: u64) {
    out.extend_from_slice(&value.to_be_bytes());
}

fn write_i64(out: &mut Vec<u8>, value: i64) {
    out.extend_from_slice(&value.to_be_bytes());
}

/// Appends a `u32`-length-prefixed byte string (§9.1: every byte string
/// carries a big-endian length prefix and is always present).
fn write_bytes(out: &mut Vec<u8>, bytes: &[u8]) {
    write_u32(out, bytes.len() as u32);
    out.extend_from_slice(bytes);
}

fn rd_u16(bytes: &[u8], offset: usize) -> Result<(u16, usize), CommandError> {
    if bytes.len() < offset + 2 {
        return Err(CommandError::Truncated {
            offset,
            needed: 2,
            remaining: bytes.len() - offset,
        });
    }
    let value = u16::from_be_bytes([bytes[offset], bytes[offset + 1]]);
    Ok((value, offset + 2))
}

fn rd_u8(bytes: &[u8], offset: usize) -> Result<(u8, usize), CommandError> {
    if bytes.len() < offset + 1 {
        return Err(CommandError::Truncated {
            offset,
            needed: 1,
            remaining: bytes.len() - offset,
        });
    }
    Ok((bytes[offset], offset + 1))
}

fn rd_u32(bytes: &[u8], offset: usize) -> Result<(u32, usize), CommandError> {
    if bytes.len() < offset + 4 {
        return Err(CommandError::Truncated {
            offset,
            needed: 4,
            remaining: bytes.len() - offset,
        });
    }
    let value = u32::from_be_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ]);
    Ok((value, offset + 4))
}

fn rd_u64(bytes: &[u8], offset: usize) -> Result<(u64, usize), CommandError> {
    if bytes.len() < offset + 8 {
        return Err(CommandError::Truncated {
            offset,
            needed: 8,
            remaining: bytes.len() - offset,
        });
    }
    let value = u64::from_be_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
        bytes[offset + 4],
        bytes[offset + 5],
        bytes[offset + 6],
        bytes[offset + 7],
    ]);
    Ok((value, offset + 8))
}

fn rd_i8(bytes: &[u8], offset: usize) -> Result<(i8, usize), CommandError> {
    if bytes.len() < offset + 1 {
        return Err(CommandError::Truncated {
            offset,
            needed: 1,
            remaining: bytes.len() - offset,
        });
    }
    Ok((bytes[offset] as i8, offset + 1))
}

fn rd_i64(bytes: &[u8], offset: usize) -> Result<(i64, usize), CommandError> {
    if bytes.len() < offset + 8 {
        return Err(CommandError::Truncated {
            offset,
            needed: 8,
            remaining: bytes.len() - offset,
        });
    }
    let mut raw = [0u8; 8];
    raw.copy_from_slice(&bytes[offset..offset + 8]);
    Ok((i64::from_be_bytes(raw), offset + 8))
}

/// Reads a `u32`-length-prefixed byte string, enforcing the configured
/// length bound before allocation (oversized lengths are rejected with
/// `InstrumentTooLong`/`Truncated`, never allocated).
fn rd_bytes(bytes: &[u8], offset: usize, max_len: u32) -> Result<(Vec<u8>, usize), CommandError> {
    let (len, offset) = rd_u32(bytes, offset)?;
    if len > max_len {
        return Err(CommandError::InstrumentTooLong(len, max_len));
    }
    let end = offset
        .checked_add(len as usize)
        .ok_or(CommandError::Truncated {
            offset,
            needed: len as usize,
            remaining: bytes.len().saturating_sub(offset),
        })?;
    if bytes.len() < end {
        return Err(CommandError::Truncated {
            offset,
            needed: len as usize,
            remaining: bytes.len() - offset,
        });
    }
    Ok((bytes[offset..end].to_vec(), end))
}

fn decode_genesis(bytes: &[u8], off: usize) -> Result<(Genesis, usize), CommandError> {
    let (instrument, off) = rd_bytes(bytes, off, MAX_INSTRUMENT_LEN)?;
    let (price_scale_exp, off) = rd_i8(bytes, off)?;
    let (account_count, mut off) = rd_u32(bytes, off)?;
    if account_count > MAX_GENESIS_ACCOUNTS {
        return Err(CommandError::GenesisAccountsLengthExceeded(
            account_count,
            MAX_GENESIS_ACCOUNTS,
        ));
    }
    let mut accounts = Vec::with_capacity(account_count as usize);
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..account_count {
        let (client_id, next_off) = rd_u64(bytes, off)?;
        let (cash, next_off) = rd_i64(bytes, next_off)?;
        let (position, next_off) = rd_i64(bytes, next_off)?;
        off = next_off;
        if !seen.insert(client_id) {
            return Err(CommandError::InvalidGenesisAccounts);
        }
        accounts.push(GenesisAccount {
            client_id,
            cash,
            position,
        });
    }
    let (market_publisher, off) = rd_u64(bytes, off)?;
    let (external_account, off) = rd_u64(bytes, off)?;
    let (max_price, off) = rd_i64(bytes, off)?;
    let (max_quantity, off) = rd_i64(bytes, off)?;
    let genesis = Genesis {
        instrument,
        price_scale_exp,
        accounts,
        market_publisher,
        external_account,
        max_price,
        max_quantity,
    };
    validate_genesis(&genesis)?;
    Ok((genesis, off))
}

fn decode_market_event(bytes: &[u8], off: usize) -> Result<(MarketEvent, usize), CommandError> {
    let (trace_seq, off) = rd_u64(bytes, off)?;
    let (event_ts_ns, off) = rd_i64(bytes, off)?;
    let (body_tag, off) = rd_u8(bytes, off)?;
    let (body, off) = match body_tag {
        BODY_TAG_QUOTE => {
            let (bid_px, off) = rd_i64(bytes, off)?;
            let (bid_qty, off) = rd_i64(bytes, off)?;
            let (ask_px, off) = rd_i64(bytes, off)?;
            let (ask_qty, off) = rd_i64(bytes, off)?;
            let body = MarketEventBody::Quote(Quote {
                bid_px,
                bid_qty,
                ask_px,
                ask_qty,
            });
            (body, off)
        }
        BODY_TAG_TRADE => {
            let (px, off) = rd_i64(bytes, off)?;
            let (qty, off) = rd_i64(bytes, off)?;
            let body = MarketEventBody::Trade(Trade { px, qty });
            (body, off)
        }
        other => return Err(CommandError::UnknownEventBodyTag(other)),
    };
    let event = MarketEvent {
        trace_seq,
        event_ts_ns,
        body,
    };
    validate_market_event(&event)?;
    Ok((event, off))
}

fn decode_submit_order(bytes: &[u8], off: usize) -> Result<(SubmitOrder, usize), CommandError> {
    let (side_tag, off) = rd_u8(bytes, off)?;
    let side = match side_tag {
        SIDE_BUY => Side::Buy,
        SIDE_SELL => Side::Sell,
        other => {
            return Err(CommandError::UnknownCommandTag(
                other,
                off.saturating_sub(1),
            ));
        }
    };
    let (limit_px, off) = rd_i64(bytes, off)?;
    let (qty, off) = rd_i64(bytes, off)?;
    let order = SubmitOrder {
        side,
        limit_px,
        qty,
    };
    validate_submit_order(&order)?;
    Ok((order, off))
}

fn decode_command(bytes: &[u8], tag: u8, off: usize) -> Result<(Command, usize), CommandError> {
    match tag {
        TAG_GENESIS => decode_genesis(bytes, off).map(|(g, end)| (Command::Genesis(g), end)),
        TAG_MARKET_EVENT => {
            decode_market_event(bytes, off).map(|(m, end)| (Command::MarketEvent(m), end))
        }
        TAG_SUBMIT_ORDER => {
            decode_submit_order(bytes, off).map(|(s, end)| (Command::SubmitOrder(s), end))
        }
        other => Err(CommandError::UnknownCommandTag(
            other,
            off.saturating_sub(1),
        )),
    }
}

// --- stateless validation (§3.1) --------------------------------------------

fn validate_genesis(g: &Genesis) -> Result<(), CommandError> {
    if g.price_scale_exp != PRICE_SCALE_EXP {
        return Err(CommandError::InvalidPriceScale(g.price_scale_exp));
    }
    if g.accounts.len() as u32 > MAX_GENESIS_ACCOUNTS {
        return Err(CommandError::GenesisAccountsLengthExceeded(
            g.accounts.len() as u32,
            MAX_GENESIS_ACCOUNTS,
        ));
    }
    if g.instrument.len() as u32 > MAX_INSTRUMENT_LEN {
        return Err(CommandError::InstrumentTooLong(
            g.instrument.len() as u32,
            MAX_INSTRUMENT_LEN,
        ));
    }
    let mut seen = std::collections::BTreeSet::new();
    for a in &g.accounts {
        if !seen.insert(a.client_id) {
            return Err(CommandError::InvalidGenesisAccounts);
        }
        if a.cash < 0 {
            return Err(CommandError::NegativeSize(a.cash));
        }
    }
    if g.max_price < MIN_POSITIVE_TICKS || g.max_price > GENESIS_MAX_PRICE_CAP {
        return Err(CommandError::OutOfBounds {
            kind: "max_price",
            value: g.max_price,
            min: MIN_POSITIVE_TICKS,
            max: GENESIS_MAX_PRICE_CAP,
            bound_id: "max_price",
        });
    }
    if g.max_quantity < MIN_POSITIVE_TICKS || g.max_quantity > GENESIS_MAX_QUANTITY_CAP {
        return Err(CommandError::OutOfBounds {
            kind: "max_quantity",
            value: g.max_quantity,
            min: MIN_POSITIVE_TICKS,
            max: GENESIS_MAX_QUANTITY_CAP,
            bound_id: "max_quantity",
        });
    }
    Ok(())
}

fn validate_market_event(m: &MarketEvent) -> Result<(), CommandError> {
    match &m.body {
        MarketEventBody::Quote(q) => {
            if q.bid_qty < 0 || q.ask_qty < 0 {
                return Err(CommandError::NegativeSize(q.bid_qty.min(q.ask_qty)));
            }
            let bid_present = q.bid_qty > 0;
            let ask_present = q.ask_qty > 0;
            if bid_present && ask_present && q.bid_px >= q.ask_px {
                return Err(CommandError::CrossedQuote {
                    bid_px: q.bid_px,
                    ask_px: q.ask_px,
                });
            }
            if bid_present && q.bid_px < MIN_POSITIVE_TICKS {
                return Err(CommandError::NonPositivePrice(q.bid_px));
            }
            if ask_present && q.ask_px < MIN_POSITIVE_TICKS {
                return Err(CommandError::NonPositivePrice(q.ask_px));
            }
        }
        MarketEventBody::Trade(t) => {
            if t.qty < 0 {
                return Err(CommandError::NegativeSize(t.qty));
            }
            if t.qty > 0 && t.px < MIN_POSITIVE_TICKS {
                return Err(CommandError::NonPositivePrice(t.px));
            }
        }
    }
    Ok(())
}

fn validate_submit_order(s: &SubmitOrder) -> Result<(), CommandError> {
    if s.limit_px < MIN_POSITIVE_TICKS || s.limit_px > MAX_PRICE_TICKS {
        return Err(CommandError::NonPositivePrice(s.limit_px));
    }
    if s.qty < MIN_POSITIVE_TICKS || s.qty > MAX_QUANTITY_LOTS {
        return Err(CommandError::NonPositiveQuantity(s.qty));
    }
    Ok(())
}
