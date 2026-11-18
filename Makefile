# ==============================================================================
# Makefile - SQBM Repomix Context Automation
# Pack repository context into structured, AI-friendly XML/Markdown outputs.
# ==============================================================================

SHELL           := /bin/bash
REPOMIX         := npx repomix
PROJECT_ROOT    := .
DOCS_DIR        := docs
CONFIG_FILE     := repomix.config.json

CONFIG_DIR := .repomix
BUILD_DIR  := repomix_build

# Default ignores to prevent artifact blowup across ad-hoc targets
COMMON_IGNORES  := "build/**,results/**,**/*.pyc,**/__pycache__/**,adapters/python/build/**,adapters/python/*.egg-info/**,Cargo.lock,tree.md"

# Default outputs
OUT_DEFAULT     := repomix-output.xml
OUT_BENCHMARKS  := repomix-benchmarks.xml
OUT_ALL         := repomix-all.md
OUT_SKELETON    := repomix-skeleton.xml
OUT_DIFFS       := repomix-diffs.xml
OUT_DOCS        := repomix-docs.xml
OUT_RUST        := repomix-rust.xml
OUT_PYTHON      := repomix-python.xml

.PHONY: help pack pack-benchmarks pack-all pack-copy pack-benchmarks-copy \
        pack-skeleton pack-diffs pack-docs pack-rust pack-python \
        tree-tokens clean pack-all-targets

# Default target
.DEFAULT_GOAL   := help

## help: Display this help message
help:
	@echo "Usage: make [target]"
	@echo ""
	@echo "Available Targets:"
	@grep -E '^## [a-zA-Z0-9_-]+:.*?$$' $(MAKEFILE_LIST) | \
		awk 'BEGIN {FS = "## |: "}; {printf "  \033[36m%-22s\033[0m %s\n", $$2, $$3}'
	@echo ""

# ==============================================================================
# Core Packing Targets
# ==============================================================================

## pack: Pack root workspace using repomix.config.json
pack:
	@echo "==> Packing workspace with $(CONFIG_FILE)..."
	$(REPOMIX)

## pack-benchmarks: Pack benchmark codebase into repomix-benchmarks.xml
pack-benchmarks:
	@echo "==> Packing benchmark codebase..."
	$(REPOMIX) $(PROJECT_ROOT) \
		--style xml \
		--ignore $(COMMON_IGNORES) \
		--output $(OUT_BENCHMARKS)

## pack-all: Pack entire repository in Markdown format
pack-all:
	@echo "==> Packing entire repository into markdown..."
	$(REPOMIX) $(PROJECT_ROOT) \
		--style markdown \
		--ignore $(COMMON_IGNORES) \
		--output $(OUT_ALL)

## pack-copy: Pack workspace and copy output directly to macOS clipboard
pack-copy:
	@echo "==> Packing workspace and copying to clipboard..."
	$(REPOMIX) --copy

## pack-benchmarks-copy: Pack benchmark codebase and copy directly to clipboard
pack-benchmarks-copy:
	@echo "==> Packing benchmark codebase and copying to clipboard..."
	$(REPOMIX) $(PROJECT_ROOT) \
		--ignore $(COMMON_IGNORES) \
		--copy \
		--output $(OUT_BENCHMARKS)

# ==============================================================================
# Specialized Subsystem Targets
# ==============================================================================

## pack-skeleton: Extract code skeletons (signatures, structs, traits) using Tree-sitter
pack-skeleton:
	@echo "==> Generating compressed code skeleton..."
	$(REPOMIX) $(PROJECT_ROOT) \
		--compress \
		--remove-comments \
		--remove-empty-lines \
		--ignore $(COMMON_IGNORES) \
		--output $(OUT_SKELETON)

## pack-diffs: Pack repository including working tree and staged git diffs
pack-diffs:
	@echo "==> Packing repository with active git diffs..."
	$(REPOMIX) $(PROJECT_ROOT) \
		--include-diffs \
		--line-numbers \
		--ignore $(COMMON_IGNORES) \
		--output $(OUT_DIFFS)

## pack-docs: Pack only architecture docs, schemas, and specifications
pack-docs:
	@echo "==> Packing documentation and specifications..."
	$(REPOMIX) $(PROJECT_ROOT) \
		--include "$(DOCS_DIR)/**,benchmarks/**,schemas/**,README.md,API.md" \
		--ignore $(COMMON_IGNORES) \
		--output $(OUT_DOCS)

## pack-rust: Pack only Rust crates (sqbm-core, sqbm-cli, sqbm-models)
pack-rust:
	@echo "==> Packing Rust crates..."
	$(REPOMIX) $(PROJECT_ROOT) \
		--include "crates/**/*.rs,crates/**/Cargo.toml,Cargo.toml" \
		--line-numbers \
		--remove-empty-lines \
		--ignore $(COMMON_IGNORES) \
		--output $(OUT_RUST)

## pack-python: Pack only Python adapters and tools
pack-python:
	@echo "==> Packing Python adapters and test files..."
	$(REPOMIX) $(PROJECT_ROOT) \
		--include "adapters/python/**/*.py,tools/**/*.py" \
		--line-numbers \
		--remove-empty-lines \
		--ignore $(COMMON_IGNORES) \
		--output $(OUT_PYTHON)


pack-all-targets:
	@mkdir -p $(BUILD_DIR)

	@echo "==> Building Rust crate context (XML & MD)..."
	npx repomix --config $(CONFIG_DIR)/rust.config.json
	npx repomix --config $(CONFIG_DIR)/rust.config.json \
		--style markdown \
		--output $(BUILD_DIR)/repomix-rust.md

	@echo "==> Building Python adapter context (XML & MD)..."
	npx repomix --config $(CONFIG_DIR)/python.config.json
	npx repomix --config $(CONFIG_DIR)/python.config.json \
		--style markdown \
		--output $(BUILD_DIR)/repomix-python.md

	@echo "==> Building Schemas & Benchmarks context (XML & MD)..."
	npx repomix --config $(CONFIG_DIR)/schemas-benchmarks.config.json
	npx repomix --config $(CONFIG_DIR)/schemas-benchmarks.config.json \
		--style markdown \
		--output $(BUILD_DIR)/repomix-schemas-and-benchmarks.md

	@echo "==> Building Documentation context (XML & MD)..."
	npx repomix --config $(CONFIG_DIR)/docs.config.json
	npx repomix --config $(CONFIG_DIR)/docs.config.json \
		--style markdown \
		--output $(BUILD_DIR)/repomix-docs.md

	@echo "==> Building Agents context (XML & MD)..."
	npx repomix --config $(CONFIG_DIR)/agents.config.json
	npx repomix --config $(CONFIG_DIR)/agents.config.json \
		--style markdown \
		--output $(BUILD_DIR)/repomix-agents.md

	@echo "==> Building Tools context (XML & MD)..."
	npx repomix --config $(CONFIG_DIR)/tools.config.json
	npx repomix --config $(CONFIG_DIR)/tools.config.json \
		--style markdown \
		--output $(BUILD_DIR)/repomix-tools.md

	@echo "==> Building Tests context (XML & MD)..."
	npx repomix --config $(CONFIG_DIR)/tests.config.json
	npx repomix --config $(CONFIG_DIR)/tests.config.json \
		--style markdown \
		--output $(BUILD_DIR)/repomix-tests.md


# 	@echo "==> Building Research Papers context (XML & MD)..."
# 	npx repomix --config $(CONFIG_DIR)/research.config.json
# 	npx repomix --config $(CONFIG_DIR)/research.config.json \
# 		--style markdown \
# 		--output $(BUILD_DIR)/repomix-research-papers.md

	@echo "==> All XML and Markdown outputs successfully generated in $(BUILD_DIR)/"

# ==============================================================================
# Token Analysis & Quality Gates
# ==============================================================================

## tree-tokens: Display hierarchical token breakdown across repository files
tree-tokens:
	@echo "==> Analyzing token distribution..."
	$(REPOMIX) $(PROJECT_ROOT) --token-count-tree --ignore $(COMMON_IGNORES)

# ==============================================================================
# Cleanup
# ==============================================================================

## clean: Remove all generated repomix output artifacts
clean:
	@echo "==> Cleaning generated Repomix bundles..."
	rm -f repomix-output.xml repomix-*.xml repomix-*.md repomix-*.json
	@echo "Clean completed."