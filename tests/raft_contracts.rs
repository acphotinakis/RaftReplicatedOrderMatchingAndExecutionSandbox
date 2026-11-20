//! Contract tests for Raft consensus implementation.
//!
//! These tests verify that the Raft contract requirements are satisfied.

use rromes::raft::{Effect, EffectCoordinator, PersistToken, RaftConfig, RaftNode};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_effect_coordinator_persistence() {
        let mut coordinator = EffectCoordinator::new();

        // Test that no persistence is pending initially
        assert!(!coordinator.is_persistence_pending());
        assert_eq!(coordinator.pending_token(), None);

        // Test starting a persistence operation
        let token = PersistToken { id: 1 };
        coordinator.start_persistence(token).unwrap();

        // Test that persistence is now pending
        assert!(coordinator.is_persistence_pending());
        assert_eq!(coordinator.pending_token(), Some(token));

        // Test completing the persistence operation
        coordinator.complete_persistence(token).unwrap();

        // Test that no persistence is pending after completion
        assert!(!coordinator.is_persistence_pending());
        assert_eq!(coordinator.pending_token(), None);
    }

    #[test]
    fn test_effect_coordinator_effects() {
        let mut coordinator = EffectCoordinator::new();

        // Test adding effects
        coordinator.add_effect(Effect::VoteRequest);
        coordinator.add_effect(Effect::AppendEntriesRequest);

        // Test processing effects
        let mut effects = Vec::new();
        coordinator.process_effects(|effect| {
            effects.push(effect);
        });

        assert_eq!(effects.len(), 2);
        assert_eq!(effects[0], Effect::VoteRequest);
        assert_eq!(effects[1], Effect::AppendEntriesRequest);
    }

    #[test]
    fn test_raft_node_creation() {
        let config = RaftConfig {
            node_id: 1,
            leader_id: None,
        };
        let node = RaftNode::new(config);
        assert_eq!(node.state().current_term, 0);
    }
}
