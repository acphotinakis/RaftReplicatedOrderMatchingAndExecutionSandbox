//! Integer OHLCV-to-quote conversion and the closed-bar strategy boundary.
//!
//! The run's [`BarParameters`] must be recorded with the trace manifest by the
//! caller. This module does not mutate the execution state or its digest.

use crate::execution::command::{MarketEventBody, Quote, Side, SubmitOrder};
use thiserror::Error;

/// Per-run parameters, in integer ticks and lots; record all three in run metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct BarParameters {
    /// Synthetic opening half-spread, in ticks (strictly positive).
    pub half_spread: i64,
    /// Quantity on each side of the opening quote, in lots.
    pub size: i64,
    /// Distance from a closed bar's close to the strategy limit, in ticks.
    pub collar: i64,
}

/// Frozen bar observation schedule written into trace manifests.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ObservationSchedule {
    /// Opening quote, liquidity clear, then closed-bar strategy callback.
    OpeningQuoteClearCloseV1,
}

/// Versioned bar-conversion metadata required for reproducible traces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BarTraceMetadata {
    /// Metadata schema version; currently exactly 1.
    pub version: u8,
    /// Integer half-spread, size, and collar.
    pub parameters: BarParameters,
    /// Fixed strategy-observation schedule.
    pub schedule: ObservationSchedule,
}

impl BarTraceMetadata {
    /// Construct validated version-one metadata for manifest persistence.
    pub fn new(parameters: BarParameters) -> Result<Self, BarError> {
        Ok(Self {
            version: 1,
            parameters: parameters.validate()?,
            schedule: ObservationSchedule::OpeningQuoteClearCloseV1,
        })
    }

    /// Validate metadata loaded from an untrusted manifest.
    pub fn validate(&self) -> Result<(), BarError> {
        if self.version != 1 {
            return Err(BarError::InvalidParameters);
        }
        self.parameters.validate()?;
        Ok(())
    }
}

/// A complete bar, visible to a strategy only after its liquidity clear.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClosedBar {
    /// Opening timestamp, supplied as signed UTC nanoseconds.
    pub open_ts_ns: i64,
    /// Closing timestamp, supplied as signed UTC nanoseconds.
    pub close_ts_ns: i64,
    /// Open in ticks.
    pub open: i64,
    /// High in ticks.
    pub high: i64,
    /// Low in ticks.
    pub low: i64,
    /// Close in ticks.
    pub close: i64,
    /// Volume in lots.
    pub volume: i64,
}

/// A strategy direction and quantity, with no future market information.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrderIntent {
    /// Buy or sell direction.
    pub side: Side,
    /// Positive order quantity in lots.
    pub quantity: i64,
}

/// Called synchronously once per closed bar, after its clear has been delivered.
/// Only the current closed bar is provided; no next opening price is exposed.
pub trait StrategyCallback {
    /// Return intents for this close. The caller retains strategy state.
    fn on_bar_close(&mut self, bar: &ClosedBar) -> Vec<OrderIntent>;
}

/// Why a last-bar intent cannot become a submitted command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotSubmittedReason {
    /// No subsequent bar exists to supply an opening quote.
    NoNextBar,
}

/// Disposition of a strategy intent; submission remains an outer-driver task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IntentDisposition {
    /// Submit this GTC limit through the replicated log before the next open.
    Submit(SubmitOrder),
    /// Do not submit a new order; existing GTC orders remain untouched.
    NotSubmitted {
        /// The original intent.
        intent: OrderIntent,
        /// Reason no order should be submitted.
        reason: NotSubmittedReason,
    },
}

/// Invalid parameters, bar values, order intent, or arithmetic overflow.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum BarError {
    /// Nonpositive spread/size or negative collar.
    #[error("invalid bar adapter parameters")]
    InvalidParameters,
    /// Invalid OHLCV bar, timestamps, or resulting quote.
    #[error("invalid bar or synthetic quote")]
    InvalidBar,
    /// A strategy generated a nonpositive quantity or invalid limit.
    #[error("invalid strategy order")]
    InvalidIntent,
    /// Integer arithmetic overflow.
    #[error("bar adapter arithmetic overflow")]
    Overflow,
}

impl BarParameters {
    /// Validate run metadata before beginning replay.
    pub fn validate(self) -> Result<Self, BarError> {
        if self.half_spread <= 0 || self.size <= 0 || self.collar < 0 {
            return Err(BarError::InvalidParameters);
        }
        Ok(self)
    }

    /// Convert a validated opening price to the synthetic two-sided quote.
    pub fn opening_quote(self, bar: &ClosedBar) -> Result<MarketEventBody, BarError> {
        self.validate()?;
        bar.validate()?;
        let bid = bar
            .open
            .checked_sub(self.half_spread)
            .ok_or(BarError::Overflow)?;
        let ask = bar
            .open
            .checked_add(self.half_spread)
            .ok_or(BarError::Overflow)?;
        if bid <= 0 {
            return Err(BarError::InvalidBar);
        }
        Ok(MarketEventBody::Quote(Quote {
            bid_px: bid,
            bid_qty: self.size,
            ask_px: ask,
            ask_qty: self.size,
        }))
    }

    /// Convert close intents into GTC limit commands or final-bar dispositions.
    pub fn decide(
        self,
        bar: &ClosedBar,
        intents: Vec<OrderIntent>,
        has_next: bool,
    ) -> Result<Vec<IntentDisposition>, BarError> {
        self.validate()?;
        bar.validate()?;
        intents
            .into_iter()
            .map(|intent| {
                if intent.quantity <= 0 {
                    return Err(BarError::InvalidIntent);
                }
                if !has_next {
                    return Ok(IntentDisposition::NotSubmitted {
                        intent,
                        reason: NotSubmittedReason::NoNextBar,
                    });
                }
                let price = match intent.side {
                    Side::Buy => bar.close.checked_add(self.collar),
                    Side::Sell => bar.close.checked_sub(self.collar),
                }
                .ok_or(BarError::Overflow)?;
                if price <= 0 {
                    return Err(BarError::InvalidIntent);
                }
                Ok(IntentDisposition::Submit(SubmitOrder {
                    side: intent.side,
                    limit_px: price,
                    qty: intent.quantity,
                }))
            })
            .collect()
    }
}

impl ClosedBar {
    /// Reject malformed bars before emitting any associated events.
    pub fn validate(&self) -> Result<(), BarError> {
        if self.open_ts_ns > self.close_ts_ns
            || self.open <= 0
            || self.close <= 0
            || self.low <= 0
            || self.high < self.low
            || self.open < self.low
            || self.open > self.high
            || self.close < self.low
            || self.close > self.high
            || self.volume < 0
        {
            return Err(BarError::InvalidBar);
        }
        Ok(())
    }
}

/// Empty quote clearing all external liquidity.
pub fn clear_quote() -> MarketEventBody {
    MarketEventBody::Quote(Quote {
        bid_px: 0,
        bid_qty: 0,
        ask_px: 0,
        ask_qty: 0,
    })
}
