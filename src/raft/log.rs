//! Validated contiguous in-memory log for the pure Raft core.
use super::LogEntry;

/// A log indexed from one; index zero denotes the empty prefix.
#[derive(Debug, Clone, Default)]
pub struct Log {
    pub(crate) entries: Vec<LogEntry>,
}
impl Log {
    /// Build a log from synchronized contiguous, nondecreasing entries.
    ///
    /// Returns `None` if any entry's index is off by one, its term is zero,
    /// its term is less than a preceding entry's term, or its term exceeds
    /// `current_term`.
    pub fn new(entries: Vec<LogEntry>, current_term: u64) -> Option<Self> {
        let mut prior = 0;
        for (offset, e) in entries.iter().enumerate() {
            if u64::try_from(offset).ok()?.checked_add(1)? != e.index
                || e.term == 0
                || e.term < prior
                || e.term > current_term
            {
                return None;
            }
            prior = e.term;
        }
        Some(Self { entries })
    }
    /// Read all entries in index order.
    pub fn entries(&self) -> &[LogEntry] {
        &self.entries
    }
    /// Last entry index; zero if empty.
    pub fn last_index(&self) -> u64 {
        self.entries.last().map_or(0, |e| e.index)
    }
    /// Term at an index; zero exists only as the empty-prefix sentinel.
    pub fn term(&self, index: u64) -> Option<u64> {
        if index == 0 {
            return Some(0);
        }
        self.entries
            .get(usize::try_from(index.checked_sub(1)?).ok()?)
            .map(|e| e.term)
    }
}
