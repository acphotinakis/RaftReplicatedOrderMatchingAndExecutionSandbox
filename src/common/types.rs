//! Shared bounded domain types and the cross-milestone digest record.
//!
//! Pricing and cash are integer ticks (1 tick = 0.0001 USD at the accepted MVP
//! scale, D-08); quantities are integer lots (1 lot = 1 share). Floating point
//! is forbidden in the deterministic core, so every constructor here validates
//! against a *configured bound window* and returns [`super::error::CommandError`]
//! instead of panicking. Floats still appear at market-data I/O boundaries
//! (provider models); they never enter these types.

use std::fmt;

use crate::common::error::CommandError;

// ---------------------------------------------------------------------------
// Configured bounds (frozen for v1; execution-model §6, ADR 0001 row 3)
// ---------------------------------------------------------------------------

/// Accepted MVP price scale: `price_scale_exp = -4`, so 1 tick = 10^-4 USD.
pub const PRICE_SCALE_EXP: i8 = -4;

/// Inclusive minimum of every positive price/quantity window.
pub const MIN_POSITIVE_TICKS: i64 = 1;

/// Inclusive maximum orderable price in ticks ($1.00 \times 10^{12}$ USD).
pub const MAX_PRICE_TICKS: i64 = 1_000_000_000_000;

/// Inclusive maximum orderable quantity in lots (1e9 shares).
pub const MAX_QUANTITY_LOTS: i64 = 1_000_000_000_000;

/// Upper bound for Genesis `max_price` parameter (ticks).
pub const GENESIS_MAX_PRICE_CAP: i64 = MAX_PRICE_TICKS;

/// Upper bound for Genesis `max_quantity` parameter (lots).
pub const GENESIS_MAX_QUANTITY_CAP: i64 = MAX_QUANTITY_LOTS;

/// Maximum number of accounts a single `Genesis` may declare.
pub const MAX_GENESIS_ACCOUNTS: u32 = 64;

/// Maximum length of the Genesis instrument byte string, in bytes.
pub const MAX_INSTRUMENT_LEN: u32 = 32;

// ---------------------------------------------------------------------------
// Bounded newtypes
// ---------------------------------------------------------------------------

macro_rules! bounded_newtype {
    ($(#[$meta:meta])* $name:ident, $min:expr, $max:expr, $bound_id:literal) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(i64);

        impl $name {
            /// Constructs `$name` from raw ticks or lots inside
            /// `[$min, $max]`; rejects (never panics) otherwise.
            pub fn new(value: i64) -> Result<Self, CommandError> {
                if !($min..=$max).contains(&value) {
                    Err(CommandError::OutOfBounds {
                        kind: stringify!($name),
                        value,
                        min: $min,
                        max: $max,
                        bound_id: $bound_id,
                    })
                } else {
                    Ok(Self(value))
                }
            }

            /// Raw integer value in ticks or lots.
            pub fn get(self) -> i64 {
                self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}", self.0)
            }
        }
    };
}

bounded_newtype!(
    /// Limit price of an order in ticks (1 tick = 0.0001 USD at scale -4).
    Price,
    MIN_POSITIVE_TICKS,
    MAX_PRICE_TICKS,
    "price"
);

bounded_newtype!(
    /// Order or quote size in lots (1 lot = 1 share).
    Quantity,
    MIN_POSITIVE_TICKS,
    MAX_QUANTITY_LOTS,
    "quantity"
);

// ---------------------------------------------------------------------------
// Canonical SHA-256 helpers and the shared digest record
// ---------------------------------------------------------------------------

/// Computes `SHA-256(domain_label || schema_version BE u16 || encoding)`
/// exactly as execution-model §9.1 prescribes for every component digest.
pub fn canonical_digest(domain_label: &str, schema_version: u16, encoding: &[u8]) -> [u8; 32] {
    use sha2::{Digest, Sha256};

    let mut hasher = Sha256::new();
    hasher.update(domain_label.as_bytes());
    hasher.update(schema_version.to_be_bytes());
    hasher.update(encoding);
    hasher.finalize().into()
}

/// Plain `SHA-256` over one buffer (used for log-prefix chains, §9.2).
pub fn sha256(bytes: &[u8]) -> [u8; 32] {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hasher.finalize().into()
}

/// Shared pure digest record contract consumed by m01-t07 (WAL), m02 (apply)
/// and m03 (state digests). All fields are replica-identical by construction:
/// node identity appears only in the non-replicated `node_id`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DigestRecord {
    /// Commit log index this digest refers to.
    pub index: u64,
    /// Raft term of the entry at `index` (0 for an empty prefix).
    pub term: u32,
    /// Replica incarnation counter; changes on restart, never replicated.
    pub incarnation: u64,
    /// Owning node identifier (non-replicated provenance only).
    pub node_id: u16,
    /// `D_log` at this prefix, 32 raw SHA-256 bytes.
    pub log_digest: [u8; 32],
    /// `D_state = SHA-256(D_book || ... || D_market)`, or all-zero when no
    /// state exists yet (empty prefix).
    pub state_digest: [u8; 32],
}

impl DigestRecord {
    /// The only legal zero-prefix record: index 0, term 0, empty hash chain.
    pub const EMPTY_PREFIX: Self = Self {
        index: 0,
        term: 0,
        incarnation: 0,
        node_id: 0,
        log_digest: [0u8; 32],
        state_digest: [0u8; 32],
    };

    /// Constructs a record, rejecting `index == 0` records that are not the
    /// exact [`EMPTY_PREFIX`](Self::EMPTY_PREFIX) (a committed entry never
    /// lives at index 0).
    pub fn new(
        index: u64,
        term: u32,
        incarnation: u64,
        node_id: u16,
        log_digest: [u8; 32],
        state_digest: [u8; 32],
    ) -> Result<Self, CommandError> {
        if index == 0 && (term != 0 || log_digest != [0u8; 32]) {
            return Err(CommandError::InvalidEmptyPrefix);
        }
        Ok(Self {
            index,
            term,
            incarnation,
            node_id,
            log_digest,
            state_digest,
        })
    }

    /// `true` when this record is the empty-prefix sentinel.
    pub fn is_empty_prefix(&self) -> bool {
        self.index == 0 && self.term == 0 && self.log_digest == [0u8; 32]
    }
}
