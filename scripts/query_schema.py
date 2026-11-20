#!/usr/bin/env python3
"""
Utility script to inspect allowed options, types, enums, and subproperties
from .opencode/opencode_schema.json.

Usage:
    python3 scripts/query_schema.py <property_name>
    python3 scripts/query_schema.py --list
"""

import sys
import json
from pathlib import Path

SCHEMA_PATH = Path(__file__).resolve().parent.parent / ".opencode" / "opencode_schema.json"

def resolve_ref(schema, ref_str):
    if not ref_str.startswith("#/"):
        return None
    parts = ref_str.lstrip("#/").split("/")
    curr = schema
    for p in parts:
        curr = curr.get(p, {})
    return curr

def describe_node(schema, node, indent=0):
    prefix = "  " * indent
    if not isinstance(node, dict):
        return f"{prefix}{node}\n"

    output = ""
    # Follow ref if present
    if "$ref" in node:
        ref_target = node["$ref"]
        resolved = resolve_ref(schema, ref_target)
        output += f"{prefix}-> References {ref_target}:\n"
        if resolved:
            output += describe_node(schema, resolved, indent + 1)
        return output

    if "description" in node:
        output += f"{prefix}Description: {node['description']}\n"
    if "type" in node:
        output += f"{prefix}Type: {node['type']}\n"
    if "enum" in node:
        output += f"{prefix}Allowed Values (Enum): {node['enum']}\n"
    if "pattern" in node:
        output += f"{prefix}Pattern (Regex): {node['pattern']}\n"
    if "minimum" in node or "maximum" in node:
        output += f"{prefix}Range: min={node.get('minimum', node.get('exclusiveMinimum'))}, max={node.get('maximum')}\n"
    if "deprecated" in node and node["deprecated"]:
        output += f"{prefix}[WARNING: DEPRECATED]\n"

    if "anyOf" in node:
        output += f"{prefix}Any of the following types:\n"
        for i, branch in enumerate(node["anyOf"]):
            output += f"{prefix}  [Option {i+1}]:\n"
            output += describe_node(schema, branch, indent + 2)

    if "items" in node:
        output += f"{prefix}Array Items:\n"
        output += describe_node(schema, node["items"], indent + 1)

    if "additionalProperties" in node and isinstance(node["additionalProperties"], dict):
        output += f"{prefix}Map Values (additionalProperties):\n"
        output += describe_node(schema, node["additionalProperties"], indent + 1)

    if "properties" in node:
        output += f"{prefix}Allowed Sub-properties (strict={node.get('additionalProperties') == False}):\n"
        for prop_name, prop_val in node["properties"].items():
            output += f"{prefix}  - {prop_name}:\n"
            output += describe_node(schema, prop_val, indent + 2)

    return output

def main():
    if not SCHEMA_PATH.exists():
        print(f"Error: Schema not found at {SCHEMA_PATH}")
        sys.exit(1)

    with open(SCHEMA_PATH) as f:
        schema = json.load(f)

    if len(sys.argv) < 2 or sys.argv[1] in ("-h", "--help"):
        print(__doc__)
        sys.exit(0)

    if sys.argv[1] in ("-l", "--list"):
        props = list(schema.get("properties", {}).keys())
        defs = list(schema.get("$defs", {}).keys())
        print("=== Top-level Configuration Keys ===")
        print(", ".join(props))
        print("\n=== Reusable Definitions ($defs) ===")
        print(", ".join(defs))
        sys.exit(0)

    query = sys.argv[1]
    props = schema.get("properties", {})
    defs = schema.get("$defs", {})

    if query in props:
        print(f"\n=== Property: '{query}' ===")
        print(describe_node(schema, props[query]))
    elif query in defs:
        print(f"\n=== Definition: '{query}' ===")
        print(describe_node(schema, defs[query]))
    else:
        # Search partial matches
        matches = [k for k in props if query.lower() in k.lower()]
        def_matches = [k for k in defs if query.lower() in k.lower()]
        if matches or def_matches:
            print(f"'{query}' not found exactly. Did you mean:")
            for m in matches:
                print(f"  - property: {m}")
            for m in def_matches:
                print(f"  - definition: {m}")
        else:
            print(f"No properties or definitions matching '{query}'. Run with --list to see all keys.")

if __name__ == "__main__":
    main()
