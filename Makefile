# Repomix upload bundles. File selection and defaults live in .repomix/.
SHELL := /bin/bash
REPOMIX ?= npx repomix
CONFIG_DIR := .repomix
BUILD_DIR := repomix_build

.DEFAULT_GOAL := help
.PHONY: help pack pack-all pack-copy pack-skeleton pack-diffs pack-rust \
        pack-docs pack-market-data pack-scripts pack-agents \
        pack-tests pack-research pack-all-targets tree-tokens clean

# Both formats use the same profile; CLI flags only select output format/path.
# The third argument is reserved for Markdown-only options such as --copy.
define pack_pair
@mkdir -p $(BUILD_DIR)
$(REPOMIX) --config $(CONFIG_DIR)/$(1).config.json --style xml --parsable-style --output-show-line-numbers --output $(BUILD_DIR)/$(2).xml
$(REPOMIX) --config $(CONFIG_DIR)/$(1).config.json --style markdown --parsable-style --output-show-line-numbers --output $(BUILD_DIR)/$(2).md $(3)
endef

## help: Show available packing targets
help:
	@echo "Usage: make [target]"
	@grep -E '^## [a-zA-Z0-9_-]+:.*$$' $(MAKEFILE_LIST) | awk 'BEGIN {FS = "## |: "}; {printf "  %-22s %s\n", $$2, $$3}'

## pack: Generate workspace XML and Markdown
pack:
	$(call pack_pair,workspace,repomix-workspace)

## pack-all: Alias for the workspace pair (archives excluded)
pack-all: pack

## pack-copy: Generate workspace pair and copy Markdown to clipboard
pack-copy:
	$(call pack_pair,workspace,repomix-workspace,--copy)

## pack-skeleton: Generate compressed overview pair; not a full-source review
pack-skeleton:
	$(call pack_pair,skeleton,repomix-skeleton)

## pack-diffs: Generate pair including staged and working-tree changes
pack-diffs:
	$(call pack_pair,diffs,repomix-diffs)

## pack-rust: Generate Rust source, tests and configuration pair
pack-rust:
	$(call pack_pair,rust,repomix-rust)

## pack-docs: Generate documentation pair without historical archives
pack-docs:
	$(call pack_pair,docs,repomix-docs)

## pack-market-data: Generate market-data subsystem pair
pack-market-data:
	$(call pack_pair,market-data,repomix-market-data)

## pack-scripts: Generate operational scripts pair
pack-scripts:
	$(call pack_pair,scripts,repomix-scripts)

## pack-agents: Generate agent definitions pair
pack-agents:
	$(call pack_pair,agents,repomix-agents)

## pack-tests: Generate integration-test pair
pack-tests:
	$(call pack_pair,tests,repomix-tests)

## pack-research: Generate research profile pair
pack-research:
	$(call pack_pair,research,repomix-research)

## pack-all-targets: Generate XML and Markdown for all subsystem profiles
pack-all-targets: pack-rust pack-docs pack-market-data pack-scripts pack-agents pack-tests pack-research

## tree-tokens: Analyze workspace token distribution using its config
tree-tokens:
	@mkdir -p $(BUILD_DIR)
	$(REPOMIX) --config $(CONFIG_DIR)/workspace.config.json --token-count-tree

## clean: Remove generated Repomix output files
clean:
	rm -f repomix-output.xml repomix-*.xml repomix-*.md repomix-*.json
	rm -rf $(BUILD_DIR)
