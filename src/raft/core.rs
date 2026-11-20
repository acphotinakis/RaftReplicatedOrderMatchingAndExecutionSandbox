//! Raft consensus core implementation.
//!
//! This module provides the core Raft consensus logic, including state management,
//! message handling, and state transitions.

/// Raft node state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// The node is a follower in the Raft protocol.
    Follower,
    /// The node is a candidate in the Raft protocol.
    Candidate,
    /// The node is a leader in the Raft protocol.
    Leader,
}

/// Raft log entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogEntry {
    /// The index of the log entry.
    pub index: u64,
    /// The term of the log entry.
    pub term: u64,
    /// The command to be applied.
    pub command: Vec<u8>,
}

/// Raft state.
#[derive(Debug)]
pub struct RaftState {
    /// Current term.
    pub current_term: u64,
    /// ID of the node that received vote in current term.
    pub voted_for: Option<u64>,
    /// Index of highest log entry known to be committed.
    pub commit_index: u64,
    /// Index of highest log entry applied to state machine.
    pub last_applied: u64,
    /// Index of last log entry appended to log.
    pub last_log_index: u64,
    /// Term of last log entry appended to log.
    pub last_log_term: u64,
}

impl Default for RaftState {
    fn default() -> Self {
        Self::new()
    }
}

impl RaftState {
    /// Creates a new Raft state.
    pub fn new() -> Self {
        RaftState {
            current_term: 0,
            voted_for: None,
            commit_index: 0,
            last_applied: 0,
            last_log_index: 0,
            last_log_term: 0,
        }
    }
}

/// Raft node configuration.
#[derive(Debug)]
pub struct RaftConfig {
    /// The ID of this node.
    pub node_id: u64,
    /// The ID of the leader node.
    pub leader_id: Option<u64>,
}

/// Raft consensus implementation.
pub struct RaftNode {
    /// The Raft state.
    pub state: RaftState,
    /// The Raft configuration.
    pub config: RaftConfig,
    /// The Raft log.
    pub log: Vec<LogEntry>,
}

impl RaftNode {
    /// Creates a new Raft node.
    pub fn new(config: RaftConfig) -> Self {
        RaftNode {
            state: RaftState::new(),
            config,
            log: Vec::new(),
        }
    }

    /// Gets the current state of the Raft node.
    pub fn state(&self) -> &RaftState {
        &self.state
    }

    /// Gets the current configuration of the Raft node.
    pub fn config(&self) -> &RaftConfig {
        &self.config
    }

    /// Gets the current log of the Raft node.
    pub fn log(&self) -> &[LogEntry] {
        &self.log
    }

    /// Appends a new entry to the log.
    pub fn append_entry(&mut self, entry: LogEntry) {
        self.state.last_log_term = entry.term;
        self.log.push(entry);
        self.state.last_log_index = self.log.len() as u64;
    }

    /// Updates the commit index.
    pub fn commit_to(&mut self, index: u64) {
        if index > self.state.commit_index {
            self.state.commit_index = index;
        }
    }

    /// Updates the last applied index.
    pub fn apply_to(&mut self, index: u64) {
        if index > self.state.last_applied {
            self.state.last_applied = index;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_raft_node_creation() {
        let config = RaftConfig {
            node_id: 1,
            leader_id: None,
        };
        let node = RaftNode::new(config);
        assert_eq!(node.state().current_term, 0);
    }

    #[test]
    fn test_raft_log_append() {
        let mut node = RaftNode::new(RaftConfig {
            node_id: 1,
            leader_id: None,
        });
        let entry = LogEntry {
            index: 1,
            term: 1,
            command: vec![1, 2, 3],
        };
        node.append_entry(entry);
        assert_eq!(node.log().len(), 1);
    }
}
