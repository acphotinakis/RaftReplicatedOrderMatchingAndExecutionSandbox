//! Exact normalization from original decimal text into the frozen market DTOs.
//!
//! Numeric inputs use the JSON number grammar: `-?(0|[1-9][0-9]*)(.[0-9]+)?`
//! followed optionally by `[eE][+-]?[0-9]+`. Whitespace, quoted JSON strings,
//! nonfinite spellings and decimal commas are rejected. Callers must pass the
//! original token/text, never a provider DTO's binary price converted to text.
//! Trailing decimal zeroes are exact; nonzero sub-tick/sub-lot fractions fail.
//!
//! Source iterator order is authoritative, including equal or regressing
//! timestamps. The caller supplies a deterministic merged source order; this
//! module never invents a quote/trade priority or sorts by timestamp. It assigns
//! contiguous trace positions, leaving request-envelope construction to replay.

use chrono::DateTime;
use thiserror::Error;

use crate::common::CommandError;
use crate::execution::command::{
    Command, MarketEvent, MarketEventBody, Quote, Request, SCHEMA_VERSION, Trade,
};

/// Exact decimal conversion failure. No rounding is performed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum DecimalError {
    /// Input does not follow the documented decimal token grammar.
    #[error("invalid decimal token")]
    Invalid,
    /// A negative price or quantity is not permitted.
    #[error("negative market value")]
    Negative,
    /// The value contains a nonzero fractional tick or lot.
    #[error("decimal is not exactly representable at the target scale")]
    Unrepresentable,
    /// The scaled value is larger than i64::MAX.
    #[error("scaled decimal exceeds signed 64-bit integer range")]
    Overflow,
}

/// A malformed record, inexact scalar or invalid trace position.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum NormalizationError {
    /// Original decimal text cannot be normalized exactly.
    #[error(transparent)]
    Decimal(#[from] DecimalError),
    /// Timestamp is not an RFC3339 calendar instant with an explicit offset.
    #[error("invalid RFC3339 timestamp (leap seconds are unsupported)")]
    InvalidTimestamp,
    /// A nonzero fractional second would be discarded beyond nanosecond precision.
    #[error("timestamp has nonzero precision beyond nanoseconds")]
    TimestampPrecision,
    /// The exact Unix nanosecond count does not fit an i64.
    #[error("timestamp is outside signed 64-bit nanosecond range")]
    TimestampOverflow,
    /// Trace positions are one-based.
    #[error("first trace position must be positive")]
    InvalidSequence,
    /// Contiguous positions would overflow u64.
    #[error("trace position overflow")]
    SequenceOverflow,
    /// The normalized body fails the existing stateless domain contract.
    #[error(transparent)]
    Domain(#[from] CommandError),
}

/// Original textual fields of a market body; no numeric DTO conversion occurs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RawMarketBody<'a> {
    /// Original quote tokens; zero quantity makes that side absent.
    Quote {
        /// Bid price in decimal USD text.
        bid_px: &'a str,
        /// Bid size in decimal share text.
        bid_qty: &'a str,
        /// Ask price in decimal USD text.
        ask_px: &'a str,
        /// Ask size in decimal share text.
        ask_qty: &'a str,
    },
    /// Original trade tokens, used as reference data by the execution model.
    Trade {
        /// Trade price in decimal USD text.
        px: &'a str,
        /// Trade size in decimal share text.
        qty: &'a str,
    },
}

/// One record in the caller's deterministic source order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RawMarketRecord<'a> {
    /// Original RFC3339 timestamp text, with explicit UTC offset.
    pub timestamp: &'a str,
    /// Original decimal price/size tokens.
    pub body: RawMarketBody<'a>,
}

/// Convert nonnegative decimal USD into exact 10^-4 USD ticks.
/// Zero is retained for absent quote sides; present-side validation is per record.
pub fn parse_price_ticks(text: &str) -> Result<i64, DecimalError> {
    scaled_decimal(text, 4)
}

/// Convert nonnegative decimal shares into exact integer lots (one share each).
pub fn parse_quantity_lots(text: &str) -> Result<i64, DecimalError> {
    scaled_decimal(text, 0)
}

// O(token length), constant auxiliary storage. Huge exponents are saturated only
// for classification; they never cause exponent-sized loops or allocations.
fn scaled_decimal(text: &str, scale: i128) -> Result<i64, DecimalError> {
    let bytes = text.as_bytes();
    let negative = bytes.first() == Some(&b'-');
    let start = usize::from(negative);
    let mut cursor = start;
    match bytes.get(cursor) {
        Some(b'0') => cursor += 1,
        Some(b'1'..=b'9') => {
            while bytes.get(cursor).is_some_and(u8::is_ascii_digit) {
                cursor += 1;
            }
        }
        _ => return Err(DecimalError::Invalid),
    }
    let mut fraction_digits = 0;
    if bytes.get(cursor) == Some(&b'.') {
        cursor += 1;
        let fraction_start = cursor;
        while bytes.get(cursor).is_some_and(u8::is_ascii_digit) {
            cursor += 1;
        }
        fraction_digits = cursor - fraction_start;
        if fraction_digits == 0 {
            return Err(DecimalError::Invalid);
        }
    }
    let mantissa_end = cursor;
    let mut exponent = 0i128;
    if matches!(bytes.get(cursor), Some(b'e' | b'E')) {
        cursor += 1;
        let exponent_negative = bytes.get(cursor) == Some(&b'-');
        if matches!(bytes.get(cursor), Some(b'+' | b'-')) {
            cursor += 1;
        }
        let exponent_start = cursor;
        while let Some(digit @ b'0'..=b'9') = bytes.get(cursor) {
            exponent = exponent
                .saturating_mul(10)
                .saturating_add(i128::from(digit - b'0'))
                .min(i128::MAX / 2);
            cursor += 1;
        }
        if cursor == exponent_start {
            return Err(DecimalError::Invalid);
        }
        if exponent_negative {
            exponent = -exponent;
        }
    }
    if cursor != bytes.len() {
        return Err(DecimalError::Invalid);
    }

    let digits = || {
        bytes[start..mantissa_end]
            .iter()
            .copied()
            .filter(u8::is_ascii_digit)
    };
    let significant = digits().skip_while(|&digit| digit == b'0').count();
    if significant == 0 {
        return Ok(0);
    }
    if negative {
        return Err(DecimalError::Negative);
    }
    let trailing_zeroes = bytes[start..mantissa_end]
        .iter()
        .rev()
        .filter(|&&digit| digit != b'.')
        .take_while(|&&digit| digit == b'0')
        .count();
    let coefficient_digits = significant - trailing_zeroes;
    let shift = exponent - fraction_digits as i128 + scale + trailing_zeroes as i128;
    if shift < 0 {
        return Err(DecimalError::Unrepresentable);
    }
    if coefficient_digits as i128 + shift > 19 {
        return Err(DecimalError::Overflow);
    }
    let mut value = 0i64;
    for digit in digits()
        .skip_while(|&digit| digit == b'0')
        .take(coefficient_digits)
    {
        value = value
            .checked_mul(10)
            .and_then(|v| v.checked_add(i64::from(digit - b'0')))
            .ok_or(DecimalError::Overflow)?;
    }
    // The digit-count check bounds this loop to at most eighteen iterations.
    for _ in 0..shift {
        value = value.checked_mul(10).ok_or(DecimalError::Overflow)?;
    }
    Ok(value)
}

/// Parse an RFC3339 instant exactly to signed Unix nanoseconds.
///
/// Explicit offsets are normalized to UTC without consulting a clock. Leap
/// seconds are rejected. Fractional digits beyond nine are accepted only when
/// all discarded digits are zero, so no source precision is silently lost.
pub fn parse_timestamp_ns(text: &str) -> Result<i64, NormalizationError> {
    let bytes = text.as_bytes();
    if bytes.len() < 20
        || !matches!(bytes.get(10), Some(b'T' | b't'))
        || bytes.iter().any(u8::is_ascii_whitespace)
    {
        return Err(NormalizationError::InvalidTimestamp);
    }
    let timestamp =
        DateTime::parse_from_rfc3339(text).map_err(|_| NormalizationError::InvalidTimestamp)?;
    if bytes.get(17..19) == Some(b"60") {
        return Err(NormalizationError::InvalidTimestamp);
    }
    if bytes.get(19) == Some(&b'.') {
        let fraction = bytes[20..]
            .iter()
            .take_while(|digit| digit.is_ascii_digit());
        if fraction.skip(9).any(|&digit| digit != b'0') {
            return Err(NormalizationError::TimestampPrecision);
        }
    }
    timestamp
        .timestamp_nanos_opt()
        .ok_or(NormalizationError::TimestampOverflow)
}

/// Normalize a complete ordered slice, assigning contiguous one-based positions.
///
/// The first position is explicit so deterministically ordered chunks can be
/// normalized without resequencing earlier chunks. Equal and regressing times
/// never reorder records. On any error no partial event vector is returned.
pub fn normalize_records(
    records: &[RawMarketRecord<'_>],
    first_trace_seq: u64,
) -> Result<Vec<MarketEvent>, NormalizationError> {
    if first_trace_seq == 0 {
        return Err(NormalizationError::InvalidSequence);
    }
    let mut events = Vec::with_capacity(records.len());
    for (offset, record) in records.iter().enumerate() {
        let trace_seq = first_trace_seq
            .checked_add(u64::try_from(offset).map_err(|_| NormalizationError::SequenceOverflow)?)
            .ok_or(NormalizationError::SequenceOverflow)?;
        let body = match record.body {
            RawMarketBody::Quote {
                bid_px,
                bid_qty,
                ask_px,
                ask_qty,
            } => MarketEventBody::Quote(Quote {
                bid_px: parse_price_ticks(bid_px)?,
                bid_qty: parse_quantity_lots(bid_qty)?,
                ask_px: parse_price_ticks(ask_px)?,
                ask_qty: parse_quantity_lots(ask_qty)?,
            }),
            RawMarketBody::Trade { px, qty } => MarketEventBody::Trade(Trade {
                px: parse_price_ticks(px)?,
                qty: parse_quantity_lots(qty)?,
            }),
        };
        let event = MarketEvent {
            trace_seq,
            event_ts_ns: parse_timestamp_ns(record.timestamp)?,
            body,
        };
        // Reuse the frozen stateless body validation. The temporary envelope's
        // client id is not a publisher claim and is never logged or returned.
        Request::new(
            SCHEMA_VERSION,
            0,
            trace_seq,
            Command::MarketEvent(event.clone()),
        )?;
        events.push(event);
    }
    Ok(events)
}
