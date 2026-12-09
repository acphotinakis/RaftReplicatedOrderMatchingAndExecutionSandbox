# Repomix upload bundles. File selection and defaults live in .repomix/.
SHELL := /bin/bash
GLOB ?= **/*.parquet
LOG_FILE ?= row_counts.log

.DEFAULT_GOAL := help
.PHONY: help test-rust data-count-rows clean


define QUERY
SELECT 
    COALESCE(file_name, 'TOTAL') AS file_name, 
    sum(num_rows) AS rows 
FROM parquet_file_metadata('$(GLOB)') 
GROUP BY ROLLUP(file_name) 
ORDER BY file_name NULLS LAST;
endef
export QUERY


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

data-count-rows:
	@duckdb -c "$$QUERY" 
	@echo "Row counts logged to $(LOG_FILE)"

## clean: Remove generated Repomix output files
clean:
	rm -rf $(BUILD_DIR)
