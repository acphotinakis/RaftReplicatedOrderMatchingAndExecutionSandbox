#!/usr/bin/env bash
set -euo pipefail

MANIFEST_PATH=""

while [[ $# -gt 0 ]]; do
    case "$1" in
        --manifest)
            MANIFEST_PATH="${2:-}"
            shift 2
            ;;
        -h|--help)
            echo "Usage: $0 [--manifest] <MANIFEST_JSON_PATH>"
            exit 0
            ;;
        -*)
            echo "Unknown argument: $1" >&2
            exit 2
            ;;
        *)
            if [[ -z "$MANIFEST_PATH" ]]; then
                MANIFEST_PATH="$1"
                shift
            else
                echo "Unexpected positional argument: $1" >&2
                exit 2
            fi
            ;;
    esac
done

if [[ -z "$MANIFEST_PATH" ]]; then
    echo "ERROR: manifest path is required" >&2
    echo "Usage: $0 [--manifest] <MANIFEST_JSON_PATH>" >&2
    exit 2
fi

if [[ ! -f "$MANIFEST_PATH" ]]; then
    echo "ERROR: manifest file does not exist: $MANIFEST_PATH" >&2
    exit 1
fi

if [[ ! -s "$MANIFEST_PATH" ]]; then
    echo "ERROR: manifest file is empty: $MANIFEST_PATH" >&2
    exit 1
fi

python3 - "$MANIFEST_PATH" <<'PYEOF'
import hashlib
import json
import os
import re
import sys

manifest_path = sys.argv[1]
HEX64_RE = re.compile(r"^[0-9a-fA-F]{64}$")

try:
    with open(manifest_path, "r", encoding="utf-8") as f:
        data = json.load(f)
except Exception as exc:
    raise SystemExit(f"ERROR: failed to parse manifest JSON {manifest_path}: {exc}")

if not isinstance(data, dict):
    raise SystemExit("ERROR: manifest root must be a JSON object")

def require_nonempty_str(obj, key, ctx):
    val = obj.get(key)
    if not isinstance(val, str) or not val.strip():
        raise SystemExit(f"ERROR: missing or empty string {ctx}.{key}")
    return val

def require_hex64(obj, key, ctx):
    val = require_nonempty_str(obj, key, ctx)
    if not HEX64_RE.match(val):
        raise SystemExit(f"ERROR: invalid 64-hex sha256 at {ctx}.{key}: {val}")
    return val

require_nonempty_str(data, "run_id", "root")
require_nonempty_str(data, "schema_version", "root")
require_nonempty_str(data, "git_commit", "root")
if not isinstance(data.get("git_dirty"), bool):
    raise SystemExit("ERROR: missing or non-boolean root.git_dirty")
require_nonempty_str(data, "host_arch", "root")

cfg = data.get("config")
if not isinstance(cfg, dict):
    raise SystemExit("ERROR: missing object root.config")
require_nonempty_str(cfg, "storage_mode", "config")
require_nonempty_str(cfg, "sync_primitive", "config")
durability = require_nonempty_str(cfg, "durability_class", "config")
if durability not in ("durable", "non-durable"):
    raise SystemExit(f"ERROR: invalid config.durability_class: {durability}")

cfg_files = data.get("config_files")
if not isinstance(cfg_files, dict) or not cfg_files:
    raise SystemExit("ERROR: missing or empty object root.config_files")
for name, meta in cfg_files.items():
    if not isinstance(meta, dict):
        raise SystemExit(f"ERROR: config_files[{name}] must be an object")
    require_hex64(meta, "sha256", f"config_files[{name}]")

workload = data.get("workload")
if not isinstance(workload, dict):
    raise SystemExit("ERROR: missing object root.workload")
require_hex64(workload, "manifest_sha256", "workload")

experiment = data.get("experiment")
if not isinstance(experiment, dict):
    raise SystemExit("ERROR: missing object root.experiment")
require_nonempty_str(experiment, "scenario_id", "experiment")
seed = experiment.get("seed")
if not (isinstance(seed, str) and seed.strip()) and not isinstance(seed, int):
    raise SystemExit("ERROR: missing or invalid experiment.seed")

env = data.get("environment")
if not isinstance(env, dict):
    raise SystemExit("ERROR: missing object root.environment")
require_nonempty_str(env, "os", "environment")
require_nonempty_str(env, "rustc_version", "environment")

validation = data.get("validation")
if not isinstance(validation, dict):
    raise SystemExit("ERROR: missing object root.validation")
verdict = require_nonempty_str(validation, "verdict", "validation")
if verdict != "PASS":
    raise SystemExit(f"ERROR: validation.verdict is '{verdict}', expected 'PASS'")

artifacts = data.get("artifacts")
if not isinstance(artifacts, list) or not artifacts:
    raise SystemExit("ERROR: missing or empty array root.artifacts")

def sha256_file(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        while True:
            chunk = f.read(65536)
            if not chunk:
                break
            h.update(chunk)
    return h.hexdigest()

for idx, item in enumerate(artifacts):
    if not isinstance(item, dict):
        raise SystemExit(f"ERROR: artifacts[{idx}] must be an object")
    art_path = require_nonempty_str(item, "path", f"artifacts[{idx}]")
    expected_sha = require_hex64(item, "sha256", f"artifacts[{idx}]")
    require_nonempty_str(item, "revision", f"artifacts[{idx}]")
    require_nonempty_str(item, "kind", f"artifacts[{idx}]")

    if not os.path.isfile(art_path):
        raise SystemExit(f"ERROR: artifact path does not exist: {art_path}")
    if os.path.getsize(art_path) == 0:
        raise SystemExit(f"ERROR: artifact file is empty: {art_path}")
    actual_sha = sha256_file(art_path)
    if actual_sha.lower() != expected_sha.lower():
        raise SystemExit(
            f"ERROR: sha256 mismatch for {art_path}: expected {expected_sha}, got {actual_sha}"
        )

print(f"Manifest verified PASS: {manifest_path} ({len(artifacts)} artifacts checked)")
PYEOF
