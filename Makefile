# Repomix upload bundles. File selection and defaults live in .repomix/.
SHELL := /bin/bash

.DEFAULT_GOAL := help
.PHONY: help test-rust clean

## help: Show available packing targets
help:
	@echo "Usage: make [target]"
	@grep -E '^## [a-zA-Z0-9_-]+:.*$$' $(MAKEFILE_LIST) | awk 'BEGIN {FS = "## |: "}; {printf "  %-22s %s\n", $$2, $$3}'

test-rust: 
	@cargo fmt --check
	@cargo check
	@cargo clippy --all-targets
	@cargo build
	@cargo test

## clean: Remove generated Repomix output files
clean:
	rm -rf $(BUILD_DIR)
