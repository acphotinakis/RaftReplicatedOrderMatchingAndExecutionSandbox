//! Deterministic trading strategy callbacks.

pub mod sma_crossover;

pub use crate::market::bar_adapter::StrategyCallback;
pub use sma_crossover::{SmaCrossover, SmaSignal, StrategyError};
