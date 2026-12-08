//! Integer 5/20 SMA crossover strategy (`execution-model.md` §11, `m06-t02`).
//!
//! Uses integer-only checked arithmetic (`long_window * sum_short > short_window * sum_long`),
//! enforces explicit warmup until `long_window` closed bars have arrived, never
//! reads future bars, and prohibits short selling in the MVP.

use std::collections::VecDeque;

use thiserror::Error;

use crate::common::StrategyConfig;
use crate::execution::command::Side;
use crate::market::bar_adapter::{ClosedBar, OrderIntent, StrategyCallback};

/// Typed errors for [`SmaCrossover`] validation and checked arithmetic.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum StrategyError {
    /// Invalid window or quantity parameters.
    #[error("invalid SMA strategy parameters: {0}")]
    InvalidParameters(&'static str),

    /// Checked integer arithmetic overflowed during SMA sum or cross-product.
    #[error("integer arithmetic overflow in SMA crossover calculation")]
    ArithmeticOverflow,
}

/// Signal state observed on a closed bar after warmup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmaSignal {
    /// Fast SMA strictly above slow SMA (`long * sum_short > short * sum_long`).
    Bullish,
    /// Fast SMA strictly below slow SMA (`long * sum_short < short * sum_long`).
    Bearish,
    /// Fast SMA equal to slow SMA (`long * sum_short == short * sum_long`).
    Neutral,
}

/// Deterministic integer 5/20 SMA crossover implementing [`StrategyCallback`].
#[derive(Debug, Clone)]
pub struct SmaCrossover {
    short_window: usize,
    long_window: usize,
    order_qty_lots: i64,
    closes: VecDeque<i64>,
    bars_seen: usize,
    in_position: bool,
    overflowed: bool,
    last_signal: Option<SmaSignal>,
}

impl SmaCrossover {
    /// Constructs a new [`SmaCrossover`] with explicit integer windows and lot size.
    pub fn new(
        short_window: usize,
        long_window: usize,
        order_qty_lots: i64,
    ) -> Result<Self, StrategyError> {
        if short_window == 0 || long_window <= short_window {
            return Err(StrategyError::InvalidParameters(
                "must satisfy 1 <= short_window < long_window",
            ));
        }
        if order_qty_lots <= 0 {
            return Err(StrategyError::InvalidParameters(
                "order_qty_lots must be > 0",
            ));
        }
        Ok(Self {
            short_window,
            long_window,
            order_qty_lots,
            closes: VecDeque::with_capacity(long_window),
            bars_seen: 0,
            in_position: false,
            overflowed: false,
            last_signal: None,
        })
    }

    /// Constructs a [`SmaCrossover`] from a validated [`StrategyConfig`].
    pub fn from_config(config: &StrategyConfig) -> Result<Self, StrategyError> {
        Self::new(
            config.short_window,
            config.long_window,
            config.order_qty_lots,
        )
    }

    /// Returns `true` if `long_window` closed bars have been observed.
    pub fn is_warmed_up(&self) -> bool {
        self.closes.len() >= self.long_window
    }

    /// Returns the number of closed bars observed so far.
    pub fn bars_seen(&self) -> usize {
        self.bars_seen
    }

    /// Returns `true` if any bar caused checked integer arithmetic overflow.
    pub fn overflowed(&self) -> bool {
        self.overflowed
    }

    /// Returns `true` if the strategy currently holds a long position.
    pub fn in_position(&self) -> bool {
        self.in_position
    }

    /// Returns the most recent post-warmup [`SmaSignal`], if any.
    pub fn last_signal(&self) -> Option<SmaSignal> {
        self.last_signal
    }

    /// Evaluates one closed bar using checked integer arithmetic, returning any
    /// generated [`OrderIntent`]s or [`StrategyError::ArithmeticOverflow`].
    pub fn evaluate_bar(&mut self, bar: &ClosedBar) -> Result<Vec<OrderIntent>, StrategyError> {
        self.bars_seen = self.bars_seen.saturating_add(1);
        if self.closes.len() == self.long_window {
            self.closes.pop_front();
        }
        self.closes.push_back(bar.close);

        if self.closes.len() < self.long_window {
            return Ok(Vec::new());
        }

        let mut sum_long: i64 = 0;
        for &px in &self.closes {
            sum_long = sum_long
                .checked_add(px)
                .ok_or(StrategyError::ArithmeticOverflow)?;
        }

        let mut sum_short: i64 = 0;
        let skip_count = self.closes.len() - self.short_window;
        for &px in self.closes.iter().skip(skip_count) {
            sum_short = sum_short
                .checked_add(px)
                .ok_or(StrategyError::ArithmeticOverflow)?;
        }

        let short_w =
            i64::try_from(self.short_window).map_err(|_| StrategyError::ArithmeticOverflow)?;
        let long_w =
            i64::try_from(self.long_window).map_err(|_| StrategyError::ArithmeticOverflow)?;

        let lhs = long_w
            .checked_mul(sum_short)
            .ok_or(StrategyError::ArithmeticOverflow)?;
        let rhs = short_w
            .checked_mul(sum_long)
            .ok_or(StrategyError::ArithmeticOverflow)?;

        let signal = match lhs.cmp(&rhs) {
            std::cmp::Ordering::Greater => SmaSignal::Bullish,
            std::cmp::Ordering::Less => SmaSignal::Bearish,
            std::cmp::Ordering::Equal => SmaSignal::Neutral,
        };
        self.last_signal = Some(signal);

        let mut intents = Vec::new();
        match signal {
            SmaSignal::Bullish if !self.in_position => {
                self.in_position = true;
                intents.push(OrderIntent {
                    side: Side::Buy,
                    quantity: self.order_qty_lots,
                });
            }
            SmaSignal::Bearish if self.in_position => {
                self.in_position = false;
                intents.push(OrderIntent {
                    side: Side::Sell,
                    quantity: self.order_qty_lots,
                });
            }
            _ => {}
        }
        Ok(intents)
    }
}

impl StrategyCallback for SmaCrossover {
    fn on_bar_close(&mut self, bar: &ClosedBar) -> Vec<OrderIntent> {
        match self.evaluate_bar(bar) {
            Ok(intents) => intents,
            Err(_) => {
                // Fail closed on overflow: emit no order intents.
                self.overflowed = true;
                Vec::new()
            }
        }
    }
}
