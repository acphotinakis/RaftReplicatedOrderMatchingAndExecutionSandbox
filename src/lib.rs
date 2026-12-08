//! Raft sandbox tooling and historical market-data ingestion.
#![warn(missing_docs)]
pub mod args;
pub mod client;
pub mod common;
pub mod execution;
pub mod market;
pub mod node;
pub mod plots;
pub mod raft;
pub mod replay;
pub mod simulator;
pub mod storage;
pub mod strategy;
pub mod transport;
pub mod utils;

pub use common::{DeterministicRng, DigestRecord, InvalidRange, Price, Quantity};
pub use execution::{Command, Outcome};
pub use market::alpaca::models::*;
pub use market::alpaca::{fetch_stock_bars, fetch_stock_quotes};
