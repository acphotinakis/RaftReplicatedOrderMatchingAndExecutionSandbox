//! Canonical state encoding and domain-separated SHA-256 digests.
//!
//! Version 1 uses big-endian integers, u32 lengths, and single-byte tags.
//! Orders encode id(index u64, ordinal u32), account u64, side u8, price,
//! original and remaining i64, status u8. Fills encode id, buy/sell ids,
//! price and quantity. Accounts encode id, cash, position, reserved cash and
//! reserved quantity. Session results carry their exact fills or typed error
//! fields as fixed-width numeric tags and associated payloads.
//! Market encodes optional canonical Genesis command body (wrapped in a v1
//! zero-key envelope), optional quote, optional trade, and trace sequence.

use super::{
    book::{Order, OrderStatus},
    command::{Command, Fill, Request, SCHEMA_VERSION, Side},
    state::AppState,
};
use crate::common::types::{canonical_digest, sha256};

/// Canonical component bytes and their hashes, in specified component order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateDigests {
    /// Book, orders, fills, accounts, sessions, market encodings.
    pub encodings: [Vec<u8>; 6],
    /// Domain separated hashes in the same order.
    pub components: [[u8; 32]; 6],
    /// SHA-256 over the six component hashes.
    pub state: [u8; 32],
    /// Cross-run economic projection bytes.
    pub econ_encoding: Vec<u8>,
    /// Cross-run economic projection hash.
    pub econ: [u8; 32],
}
fn u32v(out: &mut Vec<u8>, n: u32) {
    out.extend_from_slice(&n.to_be_bytes());
}
fn u64v(out: &mut Vec<u8>, n: u64) {
    out.extend_from_slice(&n.to_be_bytes());
}
fn i64v(out: &mut Vec<u8>, n: i64) {
    out.extend_from_slice(&n.to_be_bytes());
}
fn count(out: &mut Vec<u8>, n: usize) -> Result<(), DigestError> {
    u32v(out, u32::try_from(n).map_err(|_| DigestError::LENGTH)?);
    Ok(())
}
fn order(out: &mut Vec<u8>, o: &Order) {
    u64v(out, o.id.log_index);
    u32v(out, o.id.ordinal);
    u64v(out, o.account);
    out.push(match o.side {
        Side::Buy => 1,
        Side::Sell => 2,
    });
    i64v(out, o.limit_px);
    i64v(out, o.original);
    i64v(out, o.remaining);
    out.push(match o.status {
        OrderStatus::Open => 1,
        OrderStatus::PartiallyFilled => 2,
        OrderStatus::Filled => 3,
        OrderStatus::Expired => 4,
    });
}
fn fill(out: &mut Vec<u8>, f: &Fill) {
    u64v(out, f.index);
    u32v(out, f.ordinal);
    u64v(out, f.buy_order.log_index);
    u32v(out, f.buy_order.ordinal);
    u64v(out, f.sell_order.log_index);
    u32v(out, f.sell_order.ordinal);
    i64v(out, f.px);
    i64v(out, f.qty);
}
fn text(out: &mut Vec<u8>, value: &str) -> Result<(), DigestError> {
    count(out, value.len())?;
    out.extend_from_slice(value.as_bytes());
    Ok(())
}
fn command_error(
    out: &mut Vec<u8>,
    error: &crate::common::CommandError,
) -> Result<(), DigestError> {
    use crate::common::CommandError as E;
    match error {
        E::UnsupportedSchema(v) => {
            out.push(1);
            out.extend_from_slice(&v.to_be_bytes());
        }
        E::UnknownCommandTag(v, o) => {
            out.push(2);
            out.push(*v);
            u64v(out, *o as u64);
        }
        E::UnknownEventBodyTag(v) => {
            out.push(3);
            out.push(*v);
        }
        E::Truncated {
            offset,
            needed,
            remaining,
        } => {
            out.push(4);
            for v in [*offset, *needed, *remaining] {
                u64v(out, v as u64);
            }
        }
        E::TrailingBytes(v) => {
            out.push(5);
            u64v(out, *v as u64);
        }
        E::GenesisAccountsLengthExceeded(a, b) => {
            out.push(6);
            u32v(out, *a);
            u32v(out, *b);
        }
        E::InstrumentTooLong(a, b) => {
            out.push(7);
            u32v(out, *a);
            u32v(out, *b);
        }
        E::InvalidPriceScale(v) => {
            out.push(8);
            out.push(*v as u8);
        }
        E::InvalidGenesisAccounts => out.push(9),
        E::KeyConflict {
            client_id,
            request_sequence,
        } => {
            out.push(10);
            u64v(out, *client_id);
            u64v(out, *request_sequence);
        }
        E::NonPositiveQuantity(v) => {
            out.push(11);
            i64v(out, *v);
        }
        E::NegativeSize(v) => {
            out.push(12);
            i64v(out, *v);
        }
        E::NonPositivePrice(v) => {
            out.push(13);
            i64v(out, *v);
        }
        E::CrossedQuote { bid_px, ask_px } => {
            out.push(14);
            i64v(out, *bid_px);
            i64v(out, *ask_px);
        }
        E::OutOfBounds {
            kind,
            value,
            min,
            max,
            bound_id,
        } => {
            out.push(15);
            text(out, kind)?;
            for v in [*value, *min, *max] {
                i64v(out, v);
            }
            text(out, bound_id)?;
        }
        E::ArithmeticOverflow { op } => {
            out.push(16);
            text(out, op)?;
        }
        E::DuplicateLast(v) => {
            out.push(17);
            u64v(out, *v);
        }
        E::SequenceGap { offered, expected } => {
            out.push(18);
            u64v(out, *offered);
            u64v(out, *expected);
        }
        E::StaleSequence { offered, committed } => {
            out.push(19);
            u64v(out, *offered);
            u64v(out, *committed);
        }
        E::SequenceExhausted(v) => {
            out.push(20);
            u64v(out, *v);
        }
        E::InvalidEmptyPrefix => out.push(21),
        E::DuplicateDigestComponent => out.push(22),
        E::UnknownOutcomeTag { tag, offset } => {
            out.push(23);
            out.push(*tag);
            u64v(out, *offset as u64);
        }
        E::InvalidOutcomeRecord => out.push(24),
    };
    Ok(())
}
fn apply_error(
    out: &mut Vec<u8>,
    error: &super::validation::ApplyError,
) -> Result<(), DigestError> {
    use super::{book::BookError as B, validation::ApplyError as E};
    match error {
        E::Invalid(v) => {
            out.push(1);
            command_error(out, v)?;
        }
        E::Book(v) => {
            out.push(2);
            out.push(match v {
                B::InvalidIndex => 1,
                B::InvalidOrder => 2,
                B::ExternalAccount => 3,
                B::Overflow => 4,
            });
        }
        E::NotInitialized => out.push(3),
        E::AlreadyInitialized => out.push(4),
        E::UnknownAccount => out.push(5),
        E::Unauthorized => out.push(6),
        E::MarketSequenceRegression => out.push(7),
        E::InsufficientCash => out.push(8),
        E::InsufficientPosition => out.push(9),
        E::Bound => out.push(10),
        E::Arithmetic => out.push(11),
        E::InvalidIndex => out.push(12),
    };
    Ok(())
}
/// State cannot be represented by the frozen u32 length schema.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("canonical state length exceeds u32")]
pub struct DigestError {
    /// Failure marker.
    pub length: (),
}
impl DigestError {
    const LENGTH: Self = Self { length: () };
}
/// Encode a complete application prefix and hash each component.
pub fn state_digests(state: &AppState) -> Result<StateDigests, DigestError> {
    let mut e: [Vec<u8>; 6] = Default::default();
    let mut resting = Vec::new();
    if let Some(b) = state.book() {
        resting.extend(b.resting(Side::Buy));
        resting.extend(b.resting(Side::Sell));
    }
    count(&mut e[0], resting.len())?;
    for o in resting {
        order(&mut e[0], o);
    }
    let orders: Vec<_> = state.book().into_iter().flat_map(|b| b.orders()).collect();
    count(&mut e[1], orders.len())?;
    for o in orders {
        order(&mut e[1], o);
    }
    count(&mut e[2], state.fills.len())?;
    for f in &state.fills {
        fill(&mut e[2], f);
    }
    count(&mut e[3], state.portfolio().accounts().count())?;
    for (id, a) in state.portfolio().accounts() {
        u64v(&mut e[3], id);
        for n in [a.cash, a.position, a.reserved_cash, a.reserved_qty] {
            i64v(&mut e[3], n);
        }
    }
    count(&mut e[4], state.sessions.len())?;
    for (&id, s) in &state.sessions {
        u64v(&mut e[4], id);
        u64v(&mut e[4], s.sequence);
        e[4].extend_from_slice(&s.payload_digest);
        match &s.outcome {
            Ok(v) => {
                e[4].push(1);
                count(&mut e[4], v.fills.len())?;
                for f in &v.fills {
                    fill(&mut e[4], f);
                }
            }
            Err(error) => {
                e[4].push(2);
                apply_error(&mut e[4], error)?;
            }
        }
    }
    match state.genesis() {
        Some(g) => {
            e[5].push(1);
            let r = Request {
                schema_version: SCHEMA_VERSION,
                client_id: 0,
                request_sequence: 0,
                command: Command::Genesis(g.clone()),
            };
            let bytes = r.encode();
            count(&mut e[5], bytes.len())?;
            e[5].extend_from_slice(&bytes);
        }
        None => e[5].push(0),
    }
    match state.last_quote {
        Some(q) => {
            e[5].push(1);
            for n in [q.bid_px, q.bid_qty, q.ask_px, q.ask_qty] {
                i64v(&mut e[5], n);
            }
        }
        None => e[5].push(0),
    }
    match (state.market().last_trade_px, state.market().last_trade_qty) {
        (Some(p), Some(q)) => {
            e[5].push(1);
            i64v(&mut e[5], p);
            i64v(&mut e[5], q);
        }
        _ => e[5].push(0),
    }
    u64v(&mut e[5], state.market().last_trace_seq);
    let labels = [
        "rromes/v1/book",
        "rromes/v1/orders",
        "rromes/v1/fills",
        "rromes/v1/accounts",
        "rromes/v1/sessions",
        "rromes/v1/market",
    ];
    let components = std::array::from_fn(|i| canonical_digest(labels[i], SCHEMA_VERSION, &e[i]));
    let state_hash = sha256(&components.concat());
    // Economic projection excludes log-derived ids, including fill identifiers.
    // Histories retain only executed keys, never stale/conflicting retries.
    let mut econ_encoding = e[3].clone();
    count(&mut econ_encoding, state.history.len())?;
    for (&(client, sequence), (origin, result)) in &state.history {
        u64v(&mut econ_encoding, client);
        u64v(&mut econ_encoding, sequence);
        match result {
            Err(error) => {
                econ_encoding.push(2);
                apply_error(&mut econ_encoding, error)?;
            }
            Ok(_) => {
                econ_encoding.push(1);
                let related: Vec<_> = state
                    .fills
                    .iter()
                    .filter(|f| {
                        f.buy_order.log_index == *origin || f.sell_order.log_index == *origin
                    })
                    .collect();
                count(&mut econ_encoding, related.len())?;
                for f in related {
                    let book = state.book().ok_or(DigestError::LENGTH)?;
                    let buyer = book
                        .orders()
                        .find(|o| o.id == f.buy_order)
                        .ok_or(DigestError::LENGTH)?
                        .account;
                    let seller = book
                        .orders()
                        .find(|o| o.id == f.sell_order)
                        .ok_or(DigestError::LENGTH)?
                        .account;
                    let external = state.genesis().ok_or(DigestError::LENGTH)?.external_account;
                    let counterparty = if f.buy_order.log_index == *origin {
                        seller
                    } else {
                        buyer
                    };
                    econ_encoding.push(u8::from(counterparty == external));
                    i64v(&mut econ_encoding, f.px);
                    i64v(&mut econ_encoding, f.qty);
                }
            }
        }
    }
    let econ = canonical_digest("rromes/v1/econ", SCHEMA_VERSION, &econ_encoding);
    Ok(StateDigests {
        econ_encoding,
        econ,
        encodings: e,
        components,
        state: state_hash,
    })
}

/// Committed log entry kind for the v1 prefix hash chain.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogKind {
    /// Internal no-op; payload must be empty.
    Noop,
    /// Canonical command envelope bytes.
    Command,
}

/// Compute the next committed-prefix hash from the previous hash.
///
/// The fixed input schema is ASCII `rromes/v1/log`, previous 32-byte hash,
/// index u64 BE, term u64 BE, kind u8 (Noop=0, Command=1), then exact
/// canonical payload bytes. There is no schema-version field or length prefix
/// in this log-specific formula. Caller owns prefix order and persistence.
pub fn log_prefix_digest(
    previous: [u8; 32],
    index: u64,
    term: u64,
    kind: LogKind,
    payload: &[u8],
) -> Result<[u8; 32], LogDigestError> {
    if index == 0 || (kind == LogKind::Noop && !payload.is_empty()) {
        return Err(LogDigestError);
    }
    let mut bytes = Vec::with_capacity(61 + payload.len());
    bytes.extend_from_slice(b"rromes/v1/log");
    bytes.extend_from_slice(&previous);
    u64v(&mut bytes, index);
    u64v(&mut bytes, term);
    bytes.push(match kind {
        LogKind::Noop => 0,
        LogKind::Command => 1,
    });
    bytes.extend_from_slice(payload);
    Ok(sha256(&bytes))
}

/// Invalid log prefix parameters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("invalid log index or nonempty no-op payload")]
pub struct LogDigestError;
