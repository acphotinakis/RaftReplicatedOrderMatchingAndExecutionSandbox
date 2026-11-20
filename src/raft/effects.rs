//! Effects coordinator for Raft consensus.
//!
//! This module provides the effects coordinator that manages the ordering and
//! processing of Raft effects, ensuring deterministic behavior and proper
//! handling of effects in the Raft consensus protocol.

use std::collections::VecDeque;

/// A token that represents a pending persistence operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PersistToken {
    /// Unique identifier for the persistence operation.
    pub id: u64,
}

/// An effect that can be produced by Raft operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    /// A vote request to be sent to other nodes.
    VoteRequest,
    /// A append entries request to be sent to other nodes.
    AppendEntriesRequest,
    /// A timeout timer that should be reset.
    TimeoutTimerReset,
}

/// The effect coordinator that manages Raft effects.
pub struct EffectCoordinator {
    /// The current pending persistence operation token.
    pending_token: Option<PersistToken>,
    /// The effects that have been produced but not yet processed.
    effects: VecDeque<Effect>,
}

impl Default for EffectCoordinator {
    fn default() -> Self {
        Self::new()
    }
}

impl EffectCoordinator {
    /// Creates a new effect coordinator.
    pub fn new() -> Self {
        EffectCoordinator {
            pending_token: None,
            effects: VecDeque::new(),
        }
    }

    /// Starts a new persistence operation.
    pub fn start_persistence(&mut self, token: PersistToken) -> Result<(), &'static str> {
        if self.pending_token.is_some() {
            return Err("A persistence operation is already pending");
        }
        self.pending_token = Some(token);
        Ok(())
    }

    /// Completes a persistence operation.
    pub fn complete_persistence(&mut self, token: PersistToken) -> Result<(), &'static str> {
        match self.pending_token {
            Some(t) if t == token => {
                self.pending_token = None;
                Ok(())
            }
            Some(_) => Err("Wrong persistence token"),
            None => Err("No persistence operation is pending"),
        }
    }

    /// Adds an effect to the effect queue.
    pub fn add_effect(&mut self, effect: Effect) {
        self.effects.push_back(effect);
    }

    /// Processes effects in order.
    pub fn process_effects<F>(&mut self, mut effect_handler: F)
    where
        F: FnMut(Effect),
    {
        while let Some(effect) = self.effects.pop_front() {
            effect_handler(effect);
        }
    }

    /// Checks if there's a pending persistence operation.
    pub fn is_persistence_pending(&self) -> bool {
        self.pending_token.is_some()
    }

    /// Gets the current pending token, if any.
    pub fn pending_token(&self) -> Option<PersistToken> {
        self.pending_token
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_effect_coordinator() {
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
}
