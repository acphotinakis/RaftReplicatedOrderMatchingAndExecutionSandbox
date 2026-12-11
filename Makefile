# Repomix upload bundles. File selection and defaults live in .repomix/.
SHELL := /bin/bash
GLOB ?= **/*.parquet
LOG_FILE ?= row_counts.log

.DEFAULT_GOAL := help
.PHONY: help test-rust data-count-rows appendix submission clean
SUBMISSION_NAME ?= Photinakis_Andrew_Submission
SUBMISSION_ZIP ?= $(SUBMISSION_NAME).zip
APPENDIX_SCOPE ?= core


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

## appendix: Generate report/sections/07_appendix_code.tex (APPENDIX_SCOPE=core|all)
appendix:
	@python3 scripts/generate_appendix.py --scope "$(APPENDIX_SCOPE)"

## submission: Generate appendix, build report PDF, and package submission zip
submission: appendix
	@$(MAKE) -C report
	@rm -rf .submission_stage "$(SUBMISSION_ZIP)"
	@mkdir -p ".submission_stage/$(SUBMISSION_NAME)/data/raw/bars" ".submission_stage/$(SUBMISSION_NAME)/report"
	@cp Cargo.toml Cargo.lock rustfmt.toml README.md Makefile ".submission_stage/$(SUBMISSION_NAME)/"
	@cp -R src tests config scripts tools results ".submission_stage/$(SUBMISSION_NAME)/"
	@cp data/raw/bars/SPY_bars.parquet ".submission_stage/$(SUBMISSION_NAME)/data/raw/bars/"
	@cp report/build/Photinakis_Andrew_Report/Photinakis_Andrew_Report.pdf ".submission_stage/$(SUBMISSION_NAME)/report/Photinakis_Andrew_Report.pdf"
	@find .submission_stage \( -name '.DS_Store' -o -name '__pycache__' -o -name '.pytest_cache' -o -name '*.pyc' \) -exec rm -rf {} +
	@cd .submission_stage && zip -rq "../$(SUBMISSION_ZIP)" "$(SUBMISSION_NAME)"
	@rm -rf .submission_stage
	@ls -lh "$(SUBMISSION_ZIP)"

## clean: Remove generated Repomix output files
clean:
	rm -rf $(BUILD_DIR)
