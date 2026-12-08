//! Deterministic trading strategy callbacks (`execution-model.md` §11, `m06-t02`).

pub mod sma_crossover;

pub use crate::market::bar_adapter::StrategyCallback;
pub use sma_crossover::{SmaCrossover, SmaSignal, StrategyError};
