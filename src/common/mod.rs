//! Shared contract types, bounded newtypes, canonical digests, and the
//! seeded PRNG. `config` is reserved for m06-t01 and intentionally
//! unexported until then.
pub mod error;
pub mod rng;
pub mod types;

pub use error::{CodecError, CommandError, ExecutionError, Outcome};
pub use rng::{DeterministicRng, InvalidRange};
pub use types::{DigestRecord, Price, Quantity};
