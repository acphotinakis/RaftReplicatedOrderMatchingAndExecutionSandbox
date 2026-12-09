#!/usr/bin/env bash
set -euo pipefail

export PATH="/opt/homebrew/bin:$HOME/.cargo/bin:$PATH"

RUNTIME_DIR="runtime"
DURABILITY="durable"
SMOKE="false"
TIMEOUT_SECS="15"
BIN_PATH=""
QUIET="false"
STREAM_LOGS="${RROMES_STREAM_LOGS:-true}"

log() {
    if [[ "$QUIET" != "true" ]]; then
        printf '[%s] %s\n' "$(date '+%H:%M:%S')" "$*"
    fi
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        --runtime-dir)
            RUNTIME_DIR="${2:-}"
            shift 2
            ;;
        --durability)
            DURABILITY="${2:-}"
            shift 2
            ;;
        --smoke)
            SMOKE="true"
            shift
            ;;
        --timeout)
            TIMEOUT_SECS="${2:-}"
            shift 2
            ;;
        --bin)
            BIN_PATH="${2:-}"
            shift 2
            ;;
        --quiet)
            QUIET="true"
            shift
            ;;
        --no-stream)
            STREAM_LOGS="false"
            shift
            ;;
        *)
            echo "Unknown argument: $1" >&2
            exit 2
            ;;
    esac
done

if [[ "$DURABILITY" != "durable" && "$DURABILITY" != "memory-only" ]]; then
    echo "Invalid --durability '$DURABILITY' (expected durable or memory-only)" >&2
    exit 2
fi

CREATED_TMP="false"
if [[ -z "$RUNTIME_DIR" ]]; then
    RUNTIME_DIR="$(mktemp -d "${TMPDIR:-/tmp}/rromes_cluster.XXXXXX")"
    CREATED_TMP="true"
else
    mkdir -p "$RUNTIME_DIR"
fi

PIDS=()
TAIL_PID=""
cleanup() {
    if [[ -n "$TAIL_PID" ]] && kill -0 "$TAIL_PID" 2>/dev/null; then
        kill -TERM "$TAIL_PID" 2>/dev/null || true
        wait "$TAIL_PID" 2>/dev/null || true
    fi
    local pid
    if [[ ${#PIDS[@]} -gt 0 ]]; then
        log "Stopping cluster nodes (${PIDS[*]})..."
    fi
    for pid in "${PIDS[@]:-}"; do
        if [[ -n "$pid" ]] && kill -0 "$pid" 2>/dev/null; then
            kill -TERM "$pid" 2>/dev/null || true
        fi
    done
    local deadline=$((SECONDS + 5))
    for pid in "${PIDS[@]:-}"; do
        if [[ -n "$pid" ]]; then
            while kill -0 "$pid" 2>/dev/null && [[ $SECONDS -lt $deadline ]]; do
                sleep 0.1
            done
            if kill -0 "$pid" 2>/dev/null; then
                kill -KILL "$pid" 2>/dev/null || true
            fi
            wait "$pid" 2>/dev/null || true
        fi
    done
    if [[ "$CREATED_TMP" == "true" ]]; then
        rm -rf "$RUNTIME_DIR"
        log "Cleaned up temporary runtime directory: $RUNTIME_DIR"
    else
        log "Preserved cluster state and logs in: $RUNTIME_DIR"
    fi
}
trap cleanup EXIT INT TERM

if [[ -z "$BIN_PATH" ]]; then
    log "Building raft_replicated_order_matching_and_execution_sandbox binary..."
    cargo build --quiet --bin raft_replicated_order_matching_and_execution_sandbox
    BIN_PATH="target/debug/raft_replicated_order_matching_and_execution_sandbox"
fi
log "Using binary: $BIN_PATH"
log "Runtime directory: $RUNTIME_DIR (durability=$DURABILITY)"

# Dynamically allocate 6 free loopback ports (3 peer + 3 client); never hardcode 7001-7003.
PORTS=($(python3 -c '
import socket
socks = []
ports = []
for _ in range(6):
    s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    s.bind(("127.0.0.1", 0))
    ports.append(str(s.getsockname()[1]))
    socks.append(s)
for s in socks:
    s.close()
print(" ".join(ports))
'))

CLUSTER_TOML="$RUNTIME_DIR/cluster.toml"
cat > "$CLUSTER_TOML" <<EOF
durability_mode = "$DURABILITY"
election_timeout_min_ticks = 10
election_timeout_max_ticks = 20
tick_interval_ms = 50
max_frame_bytes = 1048576
max_inbound_queue = 256
max_outbound_queue = 256
max_digest_history = 100000
evidence_mode = true

[[nodes]]
id = 1
peer_addr = "127.0.0.1:${PORTS[0]}"
client_addr = "127.0.0.1:${PORTS[3]}"
data_dir = "$RUNTIME_DIR/node-1"

[[nodes]]
id = 2
peer_addr = "127.0.0.1:${PORTS[1]}"
client_addr = "127.0.0.1:${PORTS[4]}"
data_dir = "$RUNTIME_DIR/node-2"

[[nodes]]
id = 3
peer_addr = "127.0.0.1:${PORTS[2]}"
client_addr = "127.0.0.1:${PORTS[5]}"
data_dir = "$RUNTIME_DIR/node-3"
EOF

log "Allocated peer ports: ${PORTS[0]},${PORTS[1]},${PORTS[2]} | client ports: ${PORTS[3]},${PORTS[4]},${PORTS[5]}"
log "Wrote cluster config: $CLUSTER_TOML"

for id in 1 2 3; do
    "$BIN_PATH" node \
        --cluster-config "$CLUSTER_TOML" \
        --node-id "$id" \
        --incarnation 1 \
        --rng-seed "$id" \
        --init-fresh \
        > "$RUNTIME_DIR/node-${id}.log" 2>&1 &
    pid=$!
    PIDS+=("$pid")
    echo "$pid" > "$RUNTIME_DIR/node-${id}.pid"
    log "Spawned node-$id (pid=$pid, log=$RUNTIME_DIR/node-${id}.log)"
done

# Bounded wait for all 3 nodes to bind and print their startup banner.
deadline=$((SECONDS + TIMEOUT_SECS))
ready_count=0
while [[ $SECONDS -lt $deadline ]]; do
    ready_count=0
    for idx in 0 1 2; do
        id=$((idx + 1))
        pid="${PIDS[$idx]}"
        if ! kill -0 "$pid" 2>/dev/null; then
            echo "ERROR: node-$id (pid $pid) exited prematurely; log:" >&2
            cat "$RUNTIME_DIR/node-${id}.log" >&2 || true
            exit 1
        fi
        if grep -q "Node $id started" "$RUNTIME_DIR/node-${id}.log" 2>/dev/null; then
            ready_count=$((ready_count + 1))
        fi
    done
    if [[ $ready_count -eq 3 ]]; then
        break
    fi
    sleep 0.1
done

if [[ $ready_count -ne 3 ]]; then
    echo "ERROR: timed out waiting for 3 cluster nodes to start" >&2
    exit 1
fi

echo "3-node cluster running (runtime=$RUNTIME_DIR, ports=${PORTS[0]},${PORTS[1]},${PORTS[2]})"
log "Client endpoints: node-1=127.0.0.1:${PORTS[3]} node-2=127.0.0.1:${PORTS[4]} node-3=127.0.0.1:${PORTS[5]}"
log "Logs: $RUNTIME_DIR/node-{1,2,3}.log"
log "Inspect status: $BIN_PATH cluster-status --cluster-config $CLUSTER_TOML"

if [[ "$SMOKE" == "true" ]]; then
    sleep 0.3
    for pid in "${PIDS[@]}"; do
        if ! kill -0 "$pid" 2>/dev/null; then
            echo "ERROR: child pid $pid died during smoke window" >&2
            exit 1
        fi
    done
    echo "Cluster smoke verified; shutting down child PIDs cleanly."
    exit 0
fi

if [[ "$STREAM_LOGS" == "true" ]]; then
    log "Streaming node logs (Ctrl-C to stop cluster; pass --no-stream to log to files only)..."
    tail -n +1 -f "$RUNTIME_DIR/node-1.log" "$RUNTIME_DIR/node-2.log" "$RUNTIME_DIR/node-3.log" &
    TAIL_PID=$!
else
    log "Cluster running without stdout log streaming (logs written only to $RUNTIME_DIR/node-{1,2,3}.log; Ctrl-C to stop)..."
fi

wait "${PIDS[@]}"
