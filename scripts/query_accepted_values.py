#!/usr/bin/env python3
"""
Inspect and print all accepted values, types, enums, and constraints from .opencode/opencode_schema.json.

Usage:
    python3 scripts/query_accepted_values.py                     # Summary of all top-level properties
    python3 scripts/query_accepted_values.py <key_or_path>       # Detailed accepted values for a key/path
    python3 scripts/query_accepted_values.py --enums             # List all fields with strict enum/choice constraints
    python3 scripts/query_accepted_values.py --search <term>     # Search fields or allowed values by keyword
    python3 scripts/query_accepted_values.py --all               # Full recursive expansion of all top-level keys
    python3 scripts/query_accepted_values.py --json              # Output structured JSON
"""

import sys
import json
import argparse
from pathlib import Path

SCHEMA_PATH = Path(__file__).resolve().parent.parent / ".opencode" / "opencode_schema.json"

# Known runtime built-in actions/values documented and supported by OpenCode v2
KNOWN_RUNTIME_ANNOTATIONS = {
    "action": [
        "shell (or bash, execute)",
        "edit (or write, create)",
        "read",
        "external_directory",
        "skill",
        "subagent",
        "webfetch",
        "websearch",
        "browser",
        "glob",
        "grep",
        "lsp",
        "todowrite",
        "question",
        "doom_loop",
        "* (matches all actions)",
        "<mcp_tool_name> (e.g. from configured MCP servers)",
    ],
    "resource": [
        "<glob_or_pattern> (e.g. 'src/**', 'git *', 'cargo check*', 'https://*')",
        "* (matches all resources)",
    ],
}


def resolve_ref(schema, ref_str):
    if not ref_str or not ref_str.startswith("#/"):
        return None
    parts = ref_str.lstrip("#/").split("/")
    curr = schema
    for p in parts:
        if not isinstance(curr, dict):
            return None
        curr = curr.get(p)
        if curr is None:
            return None
    return curr


def get_accepted_value_repr(schema, node, depth=0, max_depth=6, visited=None):
    """
    Returns a clean, human-readable description of accepted values for a schema node.
    """
    if visited is None:
        visited = set()

    if not isinstance(node, dict):
        return str(node)

    if "$ref" in node:
        ref_str = node["$ref"]
        if ref_str in visited or depth > max_depth:
            return f"(ref: {ref_str.split('/')[-1]})"
        visited.add(ref_str)
        target = resolve_ref(schema, ref_str)
        if target:
            return get_accepted_value_repr(schema, target, depth + 1, max_depth, visited.copy())
        return f"Ref({ref_str})"

    # Enums
    if "enum" in node:
        enums = node["enum"]
        formatted = ", ".join(json.dumps(x) for x in enums)
        return f"enum: [{formatted}]"

    # Const
    if "const" in node:
        return f"const: {json.dumps(node['const'])}"

    # anyOf / oneOf
    branches = node.get("anyOf") or node.get("oneOf")
    if branches:
        opts = [get_accepted_value_repr(schema, b, depth + 1, max_depth, visited.copy()) for b in branches]
        # deduplicate while preserving order
        unique_opts = []
        for o in opts:
            if o not in unique_opts:
                unique_opts.append(o)
        return " | ".join(unique_opts)

    # Basic types
    t = node.get("type")
    if t == "boolean":
        return "boolean (true | false)"

    if t in ("integer", "number"):
        constraints = []
        if "minimum" in node:
            constraints.append(f">= {node['minimum']}")
        if "exclusiveMinimum" in node:
            constraints.append(f"> {node['exclusiveMinimum']}")
        if "maximum" in node:
            constraints.append(f"<= {node['maximum']}")
        if "exclusiveMaximum" in node:
            constraints.append(f"< {node['exclusiveMaximum']}")
        c_str = f" ({', '.join(constraints)})" if constraints else ""
        return f"{t}{c_str}"

    if t == "string":
        if "pattern" in node:
            return f"string (regex: /{node['pattern']}/)"
        if "format" in node:
            return f"string (format: {node['format']})"
        return "string"

    if t == "array":
        item_node = node.get("items")
        if item_node:
            item_val = get_accepted_value_repr(schema, item_node, depth + 1, max_depth, visited.copy())
            return f"array of [{item_val}]"
        return "array"

    if t == "object":
        props = node.get("properties", {})
        add_props = node.get("additionalProperties")
        if props:
            lines = []
            for p, pnode in props.items():
                req = " (required)" if p in node.get("required", []) else ""
                val = get_accepted_value_repr(schema, pnode, depth + 1, max_depth, visited.copy())
                lines.append(f"{p}{req}: {val}")
            if add_props is not False and add_props is not None:
                if isinstance(add_props, dict):
                    add_val = get_accepted_value_repr(schema, add_props, depth + 1, max_depth, visited.copy())
                    lines.append(f"[<additional_keys>]: {add_val}")
                elif add_props is True:
                    lines.append("[<additional_keys>]: any")
            return "object {\n" + "\n".join("  " * (depth + 1) + l for l in lines) + "\n" + "  " * depth + "}"
        elif isinstance(add_props, dict):
            val = get_accepted_value_repr(schema, add_props, depth + 1, max_depth, visited.copy())
            return f"map<string, {val}>"
        return "object"

    if t is None and not node:
        return "any"

    return f"type: {t or 'unknown'}"


def collect_enums(schema):
    """
    Traverses schema and collects all fields that have explicit enum or const constraints.
    """
    enums = []

    def walk(node, path=""):
        if not isinstance(node, dict):
            return

        # Follow local ref for definition checks
        if "enum" in node:
            enums.append((path, "enum", node["enum"], node.get("description", "")))
        elif "const" in node:
            enums.append((path, "const", [node["const"]], node.get("description", "")))

        for k in ("properties", "$defs"):
            if k in node and isinstance(node[k], dict):
                for sub_k, sub_node in node[k].items():
                    sub_path = f"{path}.{sub_k}" if path else sub_k
                    walk(sub_node, sub_path)

        for k in ("anyOf", "oneOf"):
            if k in node and isinstance(node[k], list):
                for i, sub_node in enumerate(node[k]):
                    walk(sub_node, f"{path}[option_{i+1}]")

        if "items" in node:
            walk(node["items"], f"{path}[]")

        if "additionalProperties" in node and isinstance(node["additionalProperties"], dict):
            walk(node["additionalProperties"], f"{path}[*]")

    walk(schema)
    return enums


def search_schema(schema, term):
    term = term.lower()
    matches = []
    props = schema.get("properties", {})
    defs = schema.get("$defs", {})

    for name, node in {**props, **defs}.items():
        desc = node.get("description", "")
        accepted = get_accepted_value_repr(schema, node, max_depth=2)
        if term in name.lower() or term in desc.lower() or term in accepted.lower():
            matches.append((name, accepted, desc))

    return matches


def find_key_or_path(schema, path_str):
    """
    Resolves dot-separated path in properties or $defs.
    E.g. 'permissions', 'AgentConfig.mode', 'policies.action'
    """
    parts = path_str.replace("[]", "").replace("/", ".").split(".")
    root_key = parts[0]

    props = schema.get("properties", {})
    defs = schema.get("$defs", {})

    target = props.get(root_key) or defs.get(root_key)
    if not target:
        # Case insensitive fallback
        for k in {**props, **defs}:
            if k.lower() == root_key.lower():
                target = props.get(k) or defs.get(k)
                break

    if not target:
        return None, None

    curr = target
    for p in parts[1:]:
        if "$ref" in curr:
            curr = resolve_ref(schema, curr["$ref"]) or curr
        if "items" in curr and isinstance(curr["items"], dict):
            curr = curr["items"]
        if "$ref" in curr:
            curr = resolve_ref(schema, curr["$ref"]) or curr
        if "properties" in curr and p in curr["properties"]:
            curr = curr["properties"][p]
        elif "additionalProperties" in curr and isinstance(curr["additionalProperties"], dict):
            curr = curr["additionalProperties"]
        else:
            return None, None

    return path_str, curr


def main():
    parser = argparse.ArgumentParser(
        description="Print all actually accepted values, types, and enums from .opencode/opencode_schema.json"
    )
    parser.add_argument("key", nargs="?", help="Property or definition name / dot-path (e.g. 'update', 'permissions', 'AgentConfig.mode')")
    parser.add_argument("-a", "--all", action="store_true", help="Print full accepted-values tree for all top-level properties")
    parser.add_argument("-e", "--enums", action="store_true", help="List all fields with strict enum or constant choices")
    parser.add_argument("-s", "--search", help="Search fields and accepted values by keyword")
    parser.add_argument("-j", "--json", action="store_true", help="Output results as JSON")

    args = parser.parse_args()

    if not SCHEMA_PATH.exists():
        print(f"Error: Schema not found at {SCHEMA_PATH}", file=sys.stderr)
        sys.exit(1)

    with open(SCHEMA_PATH) as f:
        schema = json.load(f)

    # 1. Enums mode
    if args.enums:
        enums = collect_enums(schema)
        if args.json:
            out = [{"path": p, "type": t, "values": v, "description": d} for p, t, v, d in enums]
            print(json.dumps(out, indent=2))
            return

        print("=== Strict Enum & Constant Allowed Values ===")
        print(f"Total enum/choice fields found: {len(enums)}\n")
        for path, kind, vals, desc in enums:
            vals_str = ", ".join(json.dumps(x) for x in vals)
            print(f"• {path}")
            print(f"    Allowed ({kind}): [{vals_str}]")
            if desc:
                first_line = desc.strip().splitlines()[0]
                print(f"    Description: {first_line}")
            print()
        return

    # 2. Search mode
    if args.search:
        matches = search_schema(schema, args.search)
        if args.json:
            print(json.dumps([{"name": m[0], "accepted_values": m[1], "description": m[2]} for m in matches], indent=2))
            return

        print(f"=== Search results for: '{args.search}' ({len(matches)} matches) ===\n")
        for name, accepted, desc in matches:
            print(f"• {name}")
            print(f"    Accepted: {accepted}")
            if desc:
                first_line = desc.strip().splitlines()[0]
                print(f"    Description: {first_line}")
            print()
        return

    # 3. Specific Key or Path query
    if args.key:
        matched_path, target_node = find_key_or_path(schema, args.key)
        if not target_node:
            print(f"Key or path '{args.key}' not found.")
            matches = search_schema(schema, args.key)
            if matches:
                print("\nDid you mean one of these?")
                for m in matches[:8]:
                    print(f"  - {m[0]}")
            sys.exit(1)

        accepted = get_accepted_value_repr(schema, target_node)
        desc = target_node.get("description", "")

        # Check if known runtime annotations apply
        last_segment = matched_path.split(".")[-1].lower()
        annotations = KNOWN_RUNTIME_ANNOTATIONS.get(last_segment)

        if args.json:
            data = {
                "key": matched_path,
                "description": desc,
                "schema_accepted_values": accepted,
            }
            if annotations:
                data["known_runtime_values"] = annotations
            print(json.dumps(data, indent=2))
            return

        print(f"=== Accepted Values for '{matched_path}' ===")
        if desc:
            print(f"Description: {desc}\n")
        print(f"Accepted Values / Types:\n{accepted}\n")

        if annotations:
            print("Known Built-in / Runtime Options (OpenCode v2):")
            for item in annotations:
                print(f"  • {item}")
            print()
        return

    # 4. Full dump (--all)
    if args.all:
        props = schema.get("properties", {})
        results = {}
        for p, node in props.items():
            results[p] = {
                "accepted": get_accepted_value_repr(schema, node),
                "description": node.get("description", ""),
            }

        if args.json:
            print(json.dumps(results, indent=2))
            return

        print("=== Complete Top-Level Schema Accepted Values ===")
        for p, info in sorted(results.items()):
            print(f"\n[{p}]")
            if info["description"]:
                first_line = info["description"].strip().splitlines()[0]
                print(f"  Description: {first_line}")
            print(f"  Accepted:\n    {info['accepted']}")
        return

    # 5. Default view: Clean table of all top-level configuration properties
    props = schema.get("properties", {})
    print(f"=== OpenCode Configuration Accepted Values (Total: {len(props)} properties) ===")
    print("Run `python3 scripts/query_accepted_values.py <key>` for full nested details.")
    print("Run `python3 scripts/query_accepted_values.py --enums` for all fixed enum fields.\n")

    col_w = max(len(k) for k in props.keys()) + 2
    for p, node in sorted(props.items()):
        val_repr = get_accepted_value_repr(schema, node, max_depth=1)
        # flatten multiline for table view
        val_summary = " ".join(val_repr.split())
        if len(val_summary) > 75:
            val_summary = val_summary[:72] + "..."
        deprecated = " [DEPRECATED]" if node.get("deprecated") else ""
        print(f"• {p.ljust(col_w)} : {val_summary}{deprecated}")


if __name__ == "__main__":
    main()
