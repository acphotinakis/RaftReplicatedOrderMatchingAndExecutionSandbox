# ==============================================================================
# Makefile - Raft Sandbox Repomix Context Automation
# Pack repository context into structured, AI-friendly XML/Markdown outputs.
# ==============================================================================

SHELL           := /bin/bash
REPOMIX         := npx repomix
PROJECT_ROOT    := .
DOCS_DIR        := docs
CONFIG_FILE     := repomix.config.json

CONFIG_DIR      := .repomix
BUILD_DIR       := repomix_build

# Default ignores to prevent artifact and binary data blowup across targets
COMMON_IGNORES  := "repomix_build/**,target/**,build/**,results/**,data/parquet/**,data/raw/**,runtime/**,**/*.pyc,**/__pycache__/**,Cargo.lock,tree.md"

# Default outputs
OUT_DEFAULT     := repomix-output.xml
OUT_ALL         := repomix-all.md
OUT_SKELETON    := repomix-skeleton.xml
OUT_DIFFS       := repomix-diffs.xml
OUT_DOCS        := repomix-docs.xml
OUT_RUST        := repomix-rust.xml
OUT_MARKET      := repomix-market-data.xml
OUT_SCRIPTS     := repomix-scripts.xml
OUT_AGENTS      := repomix-agents.xml

.PHONY: help pack pack-all pack-copy pack-skeleton pack-diffs \
        pack-docs pack-rust pack-market-data pack-scripts pack-agents \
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

## pack-copy: Pack workspace and copy output directly to macOS clipboard
pack-copy:
	@echo "==> Packing workspace and copying to clipboard..."
	$(REPOMIX) --copy

## pack-all: Pack entire repository in Markdown format
pack-all:
	@echo "==> Packing entire repository into markdown..."
	$(REPOMIX) $(PROJECT_ROOT) \
		--style markdown \
		--ignore $(COMMON_IGNORES) \
		--output $(OUT_ALL)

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

## pack-rust: Pack only Rust code, tests, and configuration
pack-rust:
	@echo "==> Packing Rust codebase..."
	$(REPOMIX) $(PROJECT_ROOT) \
		--include "src/**/*.rs,tests/**/*.rs,config/**/*.toml,Cargo.toml" \
		--line-numbers \
		--remove-empty-lines \
		--ignore $(COMMON_IGNORES) \
		--output $(OUT_RUST)

## pack-docs: Pack architecture docs, specifications, and project guides
pack-docs:
	@echo "==> Packing documentation and specifications..."
	$(REPOMIX) $(PROJECT_ROOT) \
		--include "$(DOCS_DIR)/**/*.md,README.md,SUMMARY.md,AGENTS.md" \
		--ignore $(COMMON_IGNORES) \
		--output $(OUT_DOCS)

## pack-market-data: Pack market data ingestion, schemas, and config
pack-market-data:
	@echo "==> Packing market data subsystem..."
	$(REPOMIX) $(PROJECT_ROOT) \
		--include "docs/market-data/**/*.md,config/market.toml,src/market/**/*.rs" \
		--line-numbers \
		--remove-empty-lines \
		--ignore $(COMMON_IGNORES) \
		--output $(OUT_MARKET)

## pack-scripts: Pack operational and orchestration shell scripts
pack-scripts:
	@echo "==> Packing cluster and experiment scripts..."
	$(REPOMIX) $(PROJECT_ROOT) \
		--include "scripts/**/*.{sh,py}" \
		--line-numbers \
		--ignore $(COMMON_IGNORES) \
		--output $(OUT_SCRIPTS)

## pack-agents: Pack AI agent roles, skills, and coordination instructions
pack-agents:
	@echo "==> Packing agent and skill definitions..."
	$(REPOMIX) $(PROJECT_ROOT) \
		--include "AGENTS.md,.agents/**/*.{md,toml,json,sh,py},.opencode/**/*.{md,toml,json,jsonc,sh,py}" \
		--ignore $(COMMON_IGNORES) \
		--output $(OUT_AGENTS)

## pack-all-targets: Build all subsystem contexts (both XML and Markdown) into repomix_build/
pack-all-targets:
	@mkdir -p $(BUILD_DIR)

	@echo "==> Building Rust context (XML & MD)..."
	$(REPOMIX) --config $(CONFIG_DIR)/rust.config.json
	$(REPOMIX) --config $(CONFIG_DIR)/rust.config.json \
		--style markdown \
		--output $(BUILD_DIR)/repomix-rust.md

	@echo "==> Building Documentation context (XML & MD)..."
	$(REPOMIX) --config $(CONFIG_DIR)/docs.config.json
	$(REPOMIX) --config $(CONFIG_DIR)/docs.config.json \
		--style markdown \
		--output $(BUILD_DIR)/repomix-docs.md

	@echo "==> Building Agents context (XML & MD)..."
	$(REPOMIX) --config $(CONFIG_DIR)/agents.config.json
	$(REPOMIX) --config $(CONFIG_DIR)/agents.config.json \
		--style markdown \
		--output $(BUILD_DIR)/repomix-agents.md

	@echo "==> Building Market Data context (XML & MD)..."
	$(REPOMIX) --config $(CONFIG_DIR)/market-data.config.json
	$(REPOMIX) --config $(CONFIG_DIR)/market-data.config.json \
		--style markdown \
		--output $(BUILD_DIR)/repomix-market-data.md

	@echo "==> Building Tests context (XML & MD)..."
	$(REPOMIX) --config $(CONFIG_DIR)/tests.config.json
	$(REPOMIX) --config $(CONFIG_DIR)/tests.config.json \
		--style markdown \
		--output $(BUILD_DIR)/repomix-tests.md

	@echo "==> Building Scripts context (XML & MD)..."
	$(REPOMIX) --config $(CONFIG_DIR)/scripts.config.json
	$(REPOMIX) --config $(CONFIG_DIR)/scripts.config.json \
		--style markdown \
		--output $(BUILD_DIR)/repomix-scripts.md

	@echo "==> Building Research context (XML & MD)..."
	$(REPOMIX) --config $(CONFIG_DIR)/research.config.json
	$(REPOMIX) --config $(CONFIG_DIR)/research.config.json \
		--style markdown \
		--output $(BUILD_DIR)/repomix-research.md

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

## clean: Remove all generated repomix output artifacts and build directory
clean:
	@echo "==> Cleaning generated Repomix bundles..."
	rm -f repomix-output.xml repomix-*.xml repomix-*.md repomix-*.json
	rm -rf $(BUILD_DIR)
	@echo "Clean completed."
