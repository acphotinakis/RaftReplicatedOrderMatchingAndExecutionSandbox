//! Shared contract types, bounded newtypes, canonical digests, cluster config,
//! and the seeded PRNG.
pub mod config;
pub mod error;
pub mod rng;
pub mod types;

pub use config::{
    ClusterConfig, ClusterNodeConfig, ConfigError, DurabilityMode, MarketAccountConfig,
    MarketConfig, StrategyConfig,
};
pub use error::{CodecError, CommandError, ExecutionError, Outcome};
pub use rng::{DeterministicRng, InvalidRange};
pub use types::{DigestRecord, Price, Quantity};
