//! Shared bounded domain types and the cross-milestone digest record.
//!
//! Pricing and cash are integer ticks (1 tick = 0.0001 USD at the accepted MVP
//! scale, D-08); quantities are integer lots (1 lot = 1 share). Floating point
//! is forbidden in the deterministic core, so every constructor here validates
//! against a *configured bound window* and returns [`super::error::CommandError`]
//! instead of panicking. Floats still appear at market-data I/O boundaries
//! (provider models); they never enter these types.

use std::{collections::BTreeMap, fmt};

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

/// Shared pure per-prefix inspection record (architecture §8.5).
///
/// Hashes are replica-comparable; node and incarnation are provenance only.
/// Component names are ordered lexicographically by their UTF-8 bytes, never
/// by the caller's insertion order. This record does not compute state hashes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DigestRecord {
    /// Commit log index this digest refers to.
    pub index: u64,
    /// Raft term of the entry at `index` (0 for an empty prefix).
    pub term: u64,
    /// Replica incarnation counter; changes on restart, never replicated.
    pub incarnation: u64,
    /// Owning node identifier (non-replicated provenance only).
    pub node_id: u64,
    /// `D_log` at this prefix, 32 raw SHA-256 bytes.
    pub log_digest: [u8; 32],
    /// `D_state = SHA-256(D_book || ... || D_market)`, or all-zero when no
    /// state exists yet (empty prefix).
    pub state_digest: [u8; 32],
    /// Canonical component-name/hash pairs, ordered by UTF-8 name bytes.
    pub component_digests: BTreeMap<String, [u8; 32]>,
}

impl DigestRecord {
    /// Zero-prefix state without node provenance. Other node/incarnation values
    /// may describe this same empty state; hashes and components remain empty.
    pub const EMPTY_PREFIX: Self = Self {
        index: 0,
        term: 0,
        incarnation: 0,
        node_id: 0,
        log_digest: [0u8; 32],
        state_digest: [0u8; 32],
        component_digests: BTreeMap::new(),
    };

    /// Constructs a record, sorting component names and rejecting duplicates.
    /// Index zero requires term zero, both zero hashes and no components;
    /// node/incarnation provenance does not affect empty-prefix identity.
    pub fn new(
        index: u64,
        term: u64,
        incarnation: u64,
        node_id: u64,
        log_digest: [u8; 32],
        state_digest: [u8; 32],
        components: Vec<(String, [u8; 32])>,
    ) -> Result<Self, CommandError> {
        if index == 0
            && (term != 0
                || log_digest != [0u8; 32]
                || state_digest != [0u8; 32]
                || !components.is_empty())
        {
            return Err(CommandError::InvalidEmptyPrefix);
        }
        let mut component_digests = BTreeMap::new();
        for (name, digest) in components {
            if component_digests.insert(name, digest).is_some() {
                return Err(CommandError::DuplicateDigestComponent);
            }
        }
        Ok(Self {
            index,
            term,
            incarnation,
            node_id,
            log_digest,
            state_digest,
            component_digests,
        })
    }

    /// Whether this is the empty state prefix, independent of node provenance.
    pub fn is_empty_prefix(&self) -> bool {
        self.index == 0
            && self.term == 0
            && self.log_digest == [0u8; 32]
            && self.state_digest == [0u8; 32]
            && self.component_digests.is_empty()
    }
}
