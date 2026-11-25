//! Integer-only account balances and reservations.
use super::validation::ApplyError;
use std::collections::BTreeMap;
/// A single account. External account balances may be negative and have no reservations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    /// Balance in ticks.
    pub cash: i64,
    /// Position in lots.
    pub position: i64,
    /// Cash reserved for resting buy limits.
    pub reserved_cash: i64,
    /// Shares reserved for resting sell limits.
    pub reserved_qty: i64,
}
/// Ordered account collection.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Portfolio {
    pub(crate) accounts: BTreeMap<u64, Account>,
}
impl Portfolio {
    /// Read a single account.
    pub fn account(&self, id: u64) -> Option<&Account> {
        self.accounts.get(&id)
    }
    /// Iterate deterministically in account-id order.
    pub fn accounts(&self) -> impl Iterator<Item = (u64, &Account)> {
        self.accounts.iter().map(|(&id, a)| (id, a))
    }
    pub(crate) fn get_mut(&mut self, id: u64) -> Result<&mut Account, ApplyError> {
        self.accounts.get_mut(&id).ok_or(ApplyError::UnknownAccount)
    }
}
