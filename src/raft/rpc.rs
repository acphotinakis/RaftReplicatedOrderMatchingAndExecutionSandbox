//! Raft RPC definitions and implementations.
//!
//! This module defines the RPC types and messages used in Raft consensus.

/// Raft RPC request types.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RpcRequest {
    /// Vote request RPC.
    VoteRequest,
    /// Append entries RPC.
    AppendEntriesRequest,
}

/// Raft RPC response types.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RpcResponseKind {
    /// Vote response RPC.
    VoteResponse,
    /// Append entries response RPC.
    AppendEntriesResponse,
}

/// Raft RPC message structure.
#[derive(Debug, Clone)]
pub struct RpcMessage {
    /// The RPC type.
    pub rpc_type: RpcRequest,
    /// The RPC message content.
    pub content: Vec<u8>,
}

/// Raft RPC response message structure.
#[derive(Debug, Clone)]
pub struct RpcResponse {
    /// The RPC type.
    pub rpc_type: RpcResponseKind,
    /// The RPC response content.
    pub content: Vec<u8>,
}

/// Raft RPC handler trait.
pub trait RpcHandler {
    /// Handles a vote request.
    fn handle_vote_request(&self, request: RpcMessage) -> RpcResponse;
    /// Handles an append entries request.
    fn handle_append_entries(&self, request: RpcMessage) -> RpcResponse;
}

/// Raft RPC client.
pub struct RpcClient {
    /// The RPC endpoint address.
    pub address: String,
}

/// Raft RPC server.
pub struct RpcServer {
    /// The RPC server address.
    pub address: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rpc_message_creation() {
        let rpc_message = RpcMessage {
            rpc_type: RpcRequest::VoteRequest,
            content: vec![1, 2, 3],
        };
        assert_eq!(rpc_message.rpc_type, RpcRequest::VoteRequest);
    }

    #[test]
    fn test_rpc_response_creation() {
        let rpc_response = RpcResponse {
            rpc_type: RpcResponseKind::VoteResponse,
            content: vec![1, 2, 3],
        };
        assert_eq!(rpc_response.rpc_type, RpcResponseKind::VoteResponse);
    }
}
