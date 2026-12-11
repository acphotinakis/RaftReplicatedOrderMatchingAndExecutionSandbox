//! Bounded length-prefixed TCP peer transport with identity validation (`D-05`, `node-runtime`).

pub mod wire;

use std::collections::BTreeMap;
use std::io;
use std::net::SocketAddr;
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};
use std::time::Duration;

use thiserror::Error;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{mpsc, watch};
use tokio::task::JoinHandle;

use crate::raft::rpc::Message;
use wire::{FrameDecoder, PeerFrame, WireError, WireLimits, decode_peer_body, encode_peer_frame};

/// Configuration for [`PeerTransport`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransportConfig {
    /// Local cluster member identity.
    pub local_id: u64,
    /// Socket address to bind for inbound peer connections.
    pub listen_addr: SocketAddr,
    /// Known cluster peers (`peer_id -> peer_addr`), excluding or including `local_id`.
    pub peers: BTreeMap<u64, SocketAddr>,
    /// Wire framing and payload limits.
    pub limits: WireLimits,
    /// Maximum buffered inbound messages before backpressure drops/rejects.
    pub max_inbound_queue: usize,
    /// Maximum buffered outbound messages per peer before `OutboundQueueFull`.
    pub max_outbound_queue: usize,
}

/// Errors returned by transport setup, framing, identity checks, or bounded queues.
#[derive(Debug, Error)]
pub enum TransportError {
    /// Underlying socket I/O error.
    #[error("transport I/O error: {0}")]
    Io(#[from] io::Error),

    /// Wire framing or canonical codec error.
    #[error("wire error: {0}")]
    Wire(#[from] WireError),

    /// Invalid transport configuration.
    #[error("invalid transport configuration: {0}")]
    InvalidConfig(&'static str),

    /// Target peer is not in the configured membership table.
    #[error("unknown peer id {0}")]
    UnknownPeer(u64),

    /// Outbound per-peer queue reached its configured capacity.
    #[error("outbound queue full for peer {peer} (capacity {capacity})")]
    OutboundQueueFull {
        /// Target peer ID.
        peer: u64,
        /// Configured queue capacity.
        capacity: usize,
    },

    /// Outbound peer worker channel closed.
    #[error("outbound channel closed for peer {0}")]
    PeerChannelClosed(u64),

    /// Peer failed identity handshake or spoofed `Message::from`.
    #[error("peer identity validation failed: expected {expected:?}, got {actual}")]
    PeerIdentityMismatch {
        /// Expected authenticated peer ID (or `None` when unknown).
        expected: Option<u64>,
        /// Claimed peer ID.
        actual: u64,
    },

    /// Connection closed before completing a frame.
    #[error("unexpected EOF from peer")]
    UnexpectedEof,
}

/// Atomic counters for transport safety and backpressure observability.
#[derive(Debug, Default)]
pub struct TransportStats {
    frames_sent: AtomicU64,
    frames_received: AtomicU64,
    rejected_unknown_peers: AtomicU64,
    rejected_identity_mismatches: AtomicU64,
    dropped_inbound_overflow: AtomicU64,
    rejected_wire_errors: AtomicU64,
}

/// Snapshot of [`TransportStats`] counters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TransportStatsSnapshot {
    /// Total Raft frames sent to peers.
    pub frames_sent: u64,
    /// Total authenticated Raft frames accepted into the inbound queue.
    pub frames_received: u64,
    /// Connections rejected due to unknown or self `Hello.node_id`.
    pub rejected_unknown_peers: u64,
    /// Connections closed due to `Message.from != authenticated_peer` or missing `Hello`.
    pub rejected_identity_mismatches: u64,
    /// Inbound messages dropped because the bounded inbound queue was full.
    pub dropped_inbound_overflow: u64,
    /// Connections closed due to wire framing/limit violations.
    pub rejected_wire_errors: u64,
}

impl TransportStats {
    fn snapshot(&self) -> TransportStatsSnapshot {
        TransportStatsSnapshot {
            frames_sent: self.frames_sent.load(Ordering::Relaxed),
            frames_received: self.frames_received.load(Ordering::Relaxed),
            rejected_unknown_peers: self.rejected_unknown_peers.load(Ordering::Relaxed),
            rejected_identity_mismatches: self.rejected_identity_mismatches.load(Ordering::Relaxed),
            dropped_inbound_overflow: self.dropped_inbound_overflow.load(Ordering::Relaxed),
            rejected_wire_errors: self.rejected_wire_errors.load(Ordering::Relaxed),
        }
    }
}

/// Clonable handle for sending Raft messages to peers through bounded queues.
#[derive(Clone)]
pub struct OutboundTransport {
    local_id: u64,
    capacity: usize,
    peer_txs: BTreeMap<u64, mpsc::Sender<Message>>,
}

impl OutboundTransport {
    /// Local member identity.
    pub fn local_id(&self) -> u64 {
        self.local_id
    }

    /// Enqueues `message` for `to` without blocking; fails explicitly when full.
    pub fn send(&self, to: u64, message: Message) -> Result<(), TransportError> {
        let Some(tx) = self.peer_txs.get(&to) else {
            return Err(TransportError::UnknownPeer(to));
        };
        tx.try_send(message).map_err(|err| match err {
            mpsc::error::TrySendError::Full(_) => TransportError::OutboundQueueFull {
                peer: to,
                capacity: self.capacity,
            },
            mpsc::error::TrySendError::Closed(_) => TransportError::PeerChannelClosed(to),
        })
    }
}

/// Bounded TCP transport for a single Raft cluster member.
pub struct PeerTransport {
    local_addr: SocketAddr,
    outbound: OutboundTransport,
    inbound_rx: mpsc::Receiver<(u64, Message)>,
    stats: Arc<TransportStats>,
    shutdown_tx: watch::Sender<bool>,
    tasks: Vec<JoinHandle<()>>,
}

impl PeerTransport {
    /// Binds the TCP listener and spawns bounded inbound/outbound peer tasks.
    pub async fn bind(config: TransportConfig) -> Result<Self, TransportError> {
        if config.local_id == 0 {
            return Err(TransportError::InvalidConfig("local_id must be non-zero"));
        }
        if config.max_inbound_queue == 0 || config.max_outbound_queue == 0 {
            return Err(TransportError::InvalidConfig(
                "queue capacities must be > 0",
            ));
        }
        if config.limits.max_frame_bytes == 0 {
            return Err(TransportError::InvalidConfig("max_frame_bytes must be > 0"));
        }

        let listener = TcpListener::bind(config.listen_addr).await?;
        let local_addr = listener.local_addr()?;
        let stats = Arc::new(TransportStats::default());
        let (inbound_tx, inbound_rx) = mpsc::channel(config.max_inbound_queue);
        let (shutdown_tx, shutdown_rx) = watch::channel(false);

        let mut peer_set = config.peers.clone();
        peer_set.remove(&config.local_id);

        let mut peer_txs = BTreeMap::new();
        let mut tasks = Vec::new();

        for (&peer_id, &peer_addr) in &peer_set {
            let (tx, rx) = mpsc::channel(config.max_outbound_queue);
            peer_txs.insert(peer_id, tx);
            let task = tokio::spawn(run_outbound_peer(
                config.local_id,
                peer_id,
                peer_addr,
                config.limits,
                rx,
                Arc::clone(&stats),
                shutdown_rx.clone(),
            ));
            tasks.push(task);
        }

        let accept_task = tokio::spawn(run_accept_loop(
            listener,
            config.local_id,
            Arc::new(peer_set),
            config.limits,
            inbound_tx,
            Arc::clone(&stats),
            shutdown_rx,
        ));
        tasks.push(accept_task);

        Ok(Self {
            local_addr,
            outbound: OutboundTransport {
                local_id: config.local_id,
                capacity: config.max_outbound_queue,
                peer_txs,
            },
            inbound_rx,
            stats,
            shutdown_tx,
            tasks,
        })
    }

    /// Actual bound TCP socket address.
    pub fn local_addr(&self) -> SocketAddr {
        self.local_addr
    }

    /// Clonable outbound sender handle.
    pub fn outbound(&self) -> OutboundTransport {
        self.outbound.clone()
    }

    /// Receives the next authenticated inbound `(from, message)` pair.
    pub async fn recv(&mut self) -> Option<(u64, Message)> {
        self.inbound_rx.recv().await
    }

    /// Non-blocking receive of an authenticated inbound `(from, message)` pair.
    pub fn try_recv(&mut self) -> Result<(u64, Message), mpsc::error::TryRecvError> {
        self.inbound_rx.try_recv()
    }

    /// Splits out the inbound receiver while retaining a handle to shutdown/stats.
    pub fn into_parts(
        self,
    ) -> (
        OutboundTransport,
        mpsc::Receiver<(u64, Message)>,
        TransportHandle,
    ) {
        let handle = TransportHandle {
            local_addr: self.local_addr,
            stats: Arc::clone(&self.stats),
            shutdown_tx: self.shutdown_tx.clone(),
            tasks: self.tasks,
        };
        (self.outbound, self.inbound_rx, handle)
    }

    /// Returns a snapshot of transport counters.
    pub fn stats(&self) -> TransportStatsSnapshot {
        self.stats.snapshot()
    }

    /// Signals background tasks to stop and aborts remaining handles.
    pub async fn shutdown(self) {
        let _ = self.shutdown_tx.send(true);
        for task in self.tasks {
            task.abort();
        }
    }
}

/// Handle for observing stats and shutting down a split [`PeerTransport`].
pub struct TransportHandle {
    local_addr: SocketAddr,
    stats: Arc<TransportStats>,
    shutdown_tx: watch::Sender<bool>,
    tasks: Vec<JoinHandle<()>>,
}

impl TransportHandle {
    /// Bound local socket address.
    pub fn local_addr(&self) -> SocketAddr {
        self.local_addr
    }

    /// Returns a snapshot of transport counters.
    pub fn stats(&self) -> TransportStatsSnapshot {
        self.stats.snapshot()
    }

    /// Signals background tasks to stop.
    pub fn shutdown(self) {
        let _ = self.shutdown_tx.send(true);
        for task in self.tasks {
            task.abort();
        }
    }
}

/// Encodes and writes a single [`PeerFrame`] over an async stream.
pub async fn write_peer_frame<W: AsyncWrite + Unpin>(
    writer: &mut W,
    frame: &PeerFrame,
    limits: WireLimits,
) -> Result<(), TransportError> {
    let encoded = encode_peer_frame(frame, limits)?;
    writer.write_all(&encoded).await?;
    writer.flush().await?;
    Ok(())
}

/// Reads and decodes one complete [`PeerFrame`] using a bounded [`FrameDecoder`].
pub async fn read_peer_frame<R: AsyncRead + Unpin>(
    reader: &mut R,
    decoder: &mut FrameDecoder,
    limits: WireLimits,
) -> Result<PeerFrame, TransportError> {
    let mut chunk = [0u8; 4096];
    loop {
        if let Some(body) = decoder.next_frame()? {
            return Ok(decode_peer_body(&body, limits)?);
        }
        let n = reader.read(&mut chunk).await?;
        if n == 0 {
            return Err(TransportError::UnexpectedEof);
        }
        decoder.push(&chunk[..n])?;
    }
}

async fn run_accept_loop(
    listener: TcpListener,
    local_id: u64,
    peers: Arc<BTreeMap<u64, SocketAddr>>,
    limits: WireLimits,
    inbound_tx: mpsc::Sender<(u64, Message)>,
    stats: Arc<TransportStats>,
    mut shutdown_rx: watch::Receiver<bool>,
) {
    loop {
        tokio::select! {
            biased;
            _ = shutdown_rx.changed() => {
                if *shutdown_rx.borrow() {
                    break;
                }
            }
            accepted = listener.accept() => {
                let Ok((stream, _addr)) = accepted else {
                    break;
                };
                let _ = stream.set_nodelay(true);
                tokio::spawn(handle_inbound_connection(
                    stream,
                    local_id,
                    Arc::clone(&peers),
                    limits,
                    inbound_tx.clone(),
                    Arc::clone(&stats),
                ));
            }
        }
    }
}

async fn handle_inbound_connection(
    mut stream: TcpStream,
    local_id: u64,
    peers: Arc<BTreeMap<u64, SocketAddr>>,
    limits: WireLimits,
    inbound_tx: mpsc::Sender<(u64, Message)>,
    stats: Arc<TransportStats>,
) {
    let mut decoder = FrameDecoder::new(limits.max_frame_bytes);
    let authenticated_peer = match read_peer_frame(&mut stream, &mut decoder, limits).await {
        Ok(PeerFrame::Hello { node_id }) => {
            if node_id == local_id || !peers.contains_key(&node_id) {
                stats.rejected_unknown_peers.fetch_add(1, Ordering::Relaxed);
                return;
            }
            node_id
        }
        Ok(PeerFrame::Raft(_)) => {
            stats
                .rejected_identity_mismatches
                .fetch_add(1, Ordering::Relaxed);
            return;
        }
        Err(TransportError::Wire(_)) => {
            stats.rejected_wire_errors.fetch_add(1, Ordering::Relaxed);
            return;
        }
        Err(_) => return,
    };

    loop {
        match read_peer_frame(&mut stream, &mut decoder, limits).await {
            Ok(PeerFrame::Raft(msg)) => {
                if msg.from != authenticated_peer {
                    stats
                        .rejected_identity_mismatches
                        .fetch_add(1, Ordering::Relaxed);
                    return;
                }
                match inbound_tx.try_send((authenticated_peer, msg)) {
                    Ok(()) => {
                        stats.frames_received.fetch_add(1, Ordering::Relaxed);
                    }
                    Err(mpsc::error::TrySendError::Full(_)) => {
                        stats
                            .dropped_inbound_overflow
                            .fetch_add(1, Ordering::Relaxed);
                    }
                    Err(mpsc::error::TrySendError::Closed(_)) => return,
                }
            }
            Ok(PeerFrame::Hello { .. }) => {
                stats
                    .rejected_identity_mismatches
                    .fetch_add(1, Ordering::Relaxed);
                return;
            }
            Err(TransportError::Wire(_)) => {
                stats.rejected_wire_errors.fetch_add(1, Ordering::Relaxed);
                return;
            }
            Err(_) => return,
        }
    }
}

async fn run_outbound_peer(
    local_id: u64,
    _peer_id: u64,
    peer_addr: SocketAddr,
    limits: WireLimits,
    mut rx: mpsc::Receiver<Message>,
    stats: Arc<TransportStats>,
    mut shutdown_rx: watch::Receiver<bool>,
) {
    let mut stream: Option<TcpStream> = None;

    loop {
        let msg = tokio::select! {
            biased;
            _ = shutdown_rx.changed() => {
                if *shutdown_rx.borrow() {
                    break;
                }
                continue;
            }
            maybe = rx.recv() => {
                match maybe {
                    Some(m) => m,
                    None => break,
                }
            }
        };

        if stream.is_none() {
            stream = connect_and_hello(local_id, peer_addr, limits).await;
        }

        if let Some(ref mut conn) = stream {
            if write_peer_frame(conn, &PeerFrame::Raft(msg.clone()), limits)
                .await
                .is_ok()
            {
                stats.frames_sent.fetch_add(1, Ordering::Relaxed);
                continue;
            }
            stream = None;
        }

        // Single immediate reconnect attempt for transient connection reset.
        tokio::time::sleep(Duration::from_millis(5)).await;
        if let Some(mut conn) = connect_and_hello(local_id, peer_addr, limits).await
            && write_peer_frame(&mut conn, &PeerFrame::Raft(msg), limits)
                .await
                .is_ok()
        {
            stats.frames_sent.fetch_add(1, Ordering::Relaxed);
            stream = Some(conn);
        }
    }
}

async fn connect_and_hello(
    local_id: u64,
    peer_addr: SocketAddr,
    limits: WireLimits,
) -> Option<TcpStream> {
    let mut conn = TcpStream::connect(peer_addr).await.ok()?;
    let _ = conn.set_nodelay(true);
    write_peer_frame(&mut conn, &PeerFrame::Hello { node_id: local_id }, limits)
        .await
        .ok()?;
    Some(conn)
}
