#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TLA_SPEC="$ROOT_DIR/scripts/tla/raft.tla"
TLA_CFG="$ROOT_DIR/scripts/tla/raft.cfg"
TLC_JAR="$ROOT_DIR/tools/tla2tools.jar"
OUT_DIR="$ROOT_DIR/docs/milestones/m04-simulation/tasks/m04-t03-faults/evidence/formal"

while [[ $# -gt 0 ]]; do
  case "$1" in
    --output)
      OUT_DIR="$2"
      shift 2
      ;;
    *)
      echo "Unknown argument: $1" >&2
      exit 2
      ;;
  esac
done

if [[ ! -f "$TLC_JAR" ]]; then
  echo "BLOCKED: missing TLC jar at $TLC_JAR" >&2
  exit 1
fi

mkdir -p "$OUT_DIR"
META_DIR="$(mktemp -d "${TMPDIR:-/tmp}/tlc-meta.XXXXXX")"
NEG_CFG="$META_DIR/raft-negative.cfg"
trap 'rm -rf "$META_DIR"' EXIT

{
  echo "=== Tool Provenance ==="
  date -u +"%Y-%m-%dT%H:%M:%SZ"
  git -C "$ROOT_DIR" rev-parse HEAD
  java -version 2>&1
  shasum -a 256 "$TLC_JAR"
} > "$OUT_DIR/tool-provenance.txt"

# 1. Negative invariant test: must fail nonzero on DeliberateFalseInvariant.
cat > "$NEG_CFG" <<'EOF'
SPECIFICATION Spec

CONSTANTS
    Nodes = {n1, n2, n3}
    MaxTerm = 2
    MaxLogLen = 2
    Clients = {c1}
    MaxSeq = 1
    Commands = {"cmd1"}
    MaxCrashes = 1

INVARIANTS
    DeliberateFalseInvariant
EOF

set +e
java -XX:+UseParallelGC -cp "$TLC_JAR" tlc2.TLC \
  -deadlock \
  -workers auto \
  -metadir "$META_DIR/neg" \
  -config "$NEG_CFG" \
  "$TLA_SPEC" > "$OUT_DIR/tlc-negative.log" 2>&1
NEG_EXIT=$?
set -e

if [[ "$NEG_EXIT" -eq 0 ]]; then
  echo "ERROR: negative invariant check unexpectedly exited 0" >&2
  exit 1
fi
echo "Negative invariant check exited $NEG_EXIT as expected."

# 2. Full bounded model check against scripts/tla/raft.cfg.
java -XX:+UseParallelGC -cp "$TLC_JAR" tlc2.TLC \
  -deadlock \
  -workers auto \
  -metadir "$META_DIR/main" \
  -config "$TLA_CFG" \
  "$TLA_SPEC" | tee "$OUT_DIR/tlc-check.log"
