---
name: dtl-latex-report
description: Draft, revise, cite, and verify the CSCI 652 Raft Replicated Order Matching and Execution Sandbox IEEEtran project report in report/ using its mapped bibliography and systems evidence. Strictly respects report/Photinakis_Andrew_Report.tex, report/artifacts/Project_ReportGuidelines&GradingRubric.pdf, and root AGENTS.md invariants.
---

# Raft Sandbox LaTeX Report Skill

Work on the CSCI 652 (Distributed Systems) project report for the **Raft Replicated Order Matching and Execution Sandbox (`rromes`)** located in `report/`, resolving all project paths from the repository root.

## Required Context

Always read the project evidence and rubric before making edits or running verification:

- `AGENTS.md`: Root project contract (pure core isolation, seeded determinism, integer-only ticks/lots, idempotency keys).
- `report/AGENTS.md`: Report-specific operating contract, rubric mapping, and prose/honesty rules.
- `report/Photinakis_Andrew_Report.tex`: Active master LaTeX document (`\documentclass[conference, letterpaper]{IEEEtran}`).
- `report/sections/`: Modular section files (`00_abstract.tex`, `01_introduction.tex`, `02_algorithms_and_design.tex`, `03_results.tex`, `04_documented_code.tex`, `05_manual.tex`, `06_conclusion.tex`).
- `report/Makefile`: Build driver targeting `report/build/Photinakis_Andrew_Report/Photinakis_Andrew_Report.pdf` via `latexmk`.
- `report/research-library.bib` and `report/research-library-index.md`: Canonical BibTeX bibliography mapped to `docs/research/`.
- `report/artifacts/Project_ReportGuidelines&GradingRubric.pdf`: Official CSCI 652 report format and grading rubric.
- `docs/report.md`: Authoritative scientific evaluation report (`G1`–`G5`, `m07-t01` `F01`–`F17`, `m07-t02` `B1`–`B4`, platform qualifications).
- `docs/specs/`: System specifications (`architecture.md`, `raft-design.md`, `execution-model.md`, `experiments.md`, `limitations.md`, `sequence-diagram.mmd`).
- `docs/research/`: Primary distributed systems papers (Ongaro & Ousterhout Raft, Schneider RSM, Gjengset, Paxos vs. Raft, TiDB HTAP).
- `docs/demo.md` and `README.md`: CLI usage, cluster execution, and manual/operational details.

## Non-Negotiable Project Invariants

1. **IEEEtran Conference Format**: Preserve `\documentclass[conference, letterpaper]{IEEEtran}`, `IEEEabrv,research-library` bibliography order, and `report/Makefile` build conventions. Never load `geometry`, `titlesec`, `biblatex`, or `biber`.
2. **CSCI 652 Rubric Coverage**: Per `report/artifacts/Project_ReportGuidelines&GradingRubric.pdf`, the report must cover:
   - Introduction (including README/project overview) (`sections/01_introduction.tex`)
   - Outline of Algorithms and Programs (algorithms/methods + block/state diagrams) (`sections/02_algorithms_and_design.tex`)
   - Results (fault-injection correctness evaluation, deterministic state parity, controlled performance baselines) (`sections/03_results.tex`)
   - Documented Code (module architecture, pure-core vs. I/O boundary, key invariants) (`sections/04_documented_code.tex`)
   - Manual (build, CLI usage, 3-node cluster demo execution) (`sections/05_manual.tex`)
   - Conclusions and References (`sections/06_conclusion.tex`, `research-library.bib`)
3. **Plain English & Self-Contained Prose (No Internal Codes)**:
   - Write **only in plain English**. Never include internal milestone or task codes (such as `m07-t01`, `m07-t02`, `m05-t03`, `m06-t03`, `m04-t03`) or opaque internal test/scenario IDs (`F01`–`F17`, `B1`–`B4`, `R1`–`R7`, `G1`–`G5`, `LIVE-01`) without plain-English names and full explanations.
   - Write **as if the reader does not have direct access to the codebase**. Do not use internal file paths (`src/...`, `docs/milestones/...`) as substitutes for explanation; explain every algorithm, data structure, protocol, and experiment directly in prose, diagrams, and tables.
3. **Empirical Honesty & Platform Qualification**:
   - **Safety, Determinism, Recovery, Idempotency, Conditional Liveness (`G1`, `G2`, `G4`, `G5`)**: Verified by `m07-t01` (`F01`–`F16` `PASS`, `F17` snapshot installation `DEFERRED`) and `check-digest-history` ($\Delta D = 0$).
   - **Crash Durability (`G3`)**: Platform-qualified—protocol/recovery tests pass on macOS (`Darwin 25.6.0`, `F_FULLFSYNC`), but `durability_class` is `non-durable` (`g3_eligible: false`). Physical media durability requires Linux `fdatasync` with verified write-cache flushing.
   - **Explicit Non-Claims**: Never claim HFT/ultra-low-latency performance, network-level "exactly-once delivery" (it is effectively-once logical execution via `(client_id, request_sequence)`), dynamic membership/snapshots (`F17` deferred), or Linux `perf` counters.
4. **Zero Margin Spills**: 0 overfull `\hbox` warnings allowed. Wrap long Rust/CLI identifiers with `\allowbreak` and format tables cleanly with `booktabs` / `tabularx`.
5. **Citation Integrity**: Never output raw bracket markers like `[cite: X]`. All citations must use `\cite{...}` referencing verified entries in `report/research-library.bib`.

## Roles & Responsibilities

- **Implementer**: Apply authorized text, math, diagram, table, or citation changes inside `report/Photinakis_Andrew_Report.tex` and `report/sections/*.tex`. Preserve exact metrics from `docs/report.md` and `results/`.
- **Reviewer**: Audit prose, sources, citations, rubric coverage, margin boxes, and platform qualifications without editing source.
- **Verifier**: Run `verify_paper.py --build` and inspect `report/build/Photinakis_Andrew_Report/Photinakis_Andrew_Report.log`, `.blg`, and rendered PDF pages.

## Work and Verification Procedure

1. **Context & Diff Inspection**: Consult the reference guides before editing:
   - [evidence-map.md](references/evidence-map.md) for verified `G1`–`G5`, `F01`–`F17`, and `B1`–`B4` metrics.
   - [citations.md](references/citations.md) for BibTeX rules and `docs/research/` literature mapping.
   - [style.md](references/style.md) for distributed systems academic prose standards.
   - [latex.md](references/latex.md) for IEEEtran layout, rubric mapping, and float rules.
   - [verification.md](references/verification.md) for automated build and acceptance gates.
2. **Execute Edits**: Make focused modifications to `report/Photinakis_Andrew_Report.tex` and `report/sections/*.tex`.
3. **Automated Verification**: From workspace root, run:
   ```bash
   python3 .agents/skills/dtl-latex-report/scripts/verify_paper.py --build
   ```
   Or build directly via `make -C report`.
4. **Audit Acceptance**:
   - Confirm `verify_paper.py --build` exits `0` with `PASS: checked`.
   - Confirm zero `Overfull \hbox` warnings and zero undefined citations/references in `report/build/Photinakis_Andrew_Report/Photinakis_Andrew_Report.log` and `.blg`.
   - Visually inspect changed pages in `report/build/Photinakis_Andrew_Report/Photinakis_Andrew_Report.pdf`.
