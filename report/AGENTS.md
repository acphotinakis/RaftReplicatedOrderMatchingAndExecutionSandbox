# AGENTS.md — CSCI 652 Raft Sandbox Project Report

## 1. Document Identity & Purpose

This directory (`report/`) contains the CSCI 652 (Distributed Systems) final project report for the **Raft Replicated Order Matching and Execution Sandbox (`rromes`)**, formatted using the IEEE conference template (`IEEEtran.cls`).

* **Title**: *Deterministic Order Matching and Portfolio Execution over Raft Consensus*
* **Author**: Andrew Photinakis (Department of Computer Science, Golisano College of Computing and Information Sciences, Rochester Institute of Technology)
* **Master Document**: `Photinakis_Andrew_Report.tex`
* **Target Output**: `build/Photinakis_Andrew_Report/Photinakis_Andrew_Report.pdf` (compiled via `make` / `latexmk`)
* **Primary Scope**: Designing, implementing, and evaluating a fixed 3-node Raft consensus cluster coupled with a deterministic Central Limit Order Book (CLOB) and integer-only portfolio state machine, demonstrating identical replicated state ($\Delta D = 0$) across leader failures and crash recovery.

---

## 2. CSCI 652 Rubric Requirements

Per `artifacts/Project_ReportGuidelines&GradingRubric.pdf`, the report must address distributed computing principles (consensus, consistency, fault-tolerance) and include:

1. **Introduction (including Readme)** — Problem motivation, project overview, and system scope (`sections/01_introduction.tex`).
2. **Outline of Algorithms and Programs** —
   * **Algorithms/methods**: Raft leader election, log replication, write-ahead log (WAL) durability, idempotent client sessions, deterministic CLOB price-time matching, and integer-only portfolio accounting (`sections/02_algorithms_and_design.tex`).
   * **Block Diagrams / State Diagrams**: Cluster architecture, pure-core vs. I/O separation, Raft server state transitions, and client-to-commit sequence flow.
3. **Results** — Fault-injection correctness evaluation (leader crashes, network partitions, duplicate retries, crash recovery) and controlled performance baselines isolating execution, WAL flushing, and quorum replication (`sections/03_results.tex`).
4. **Documented Code** — Crate/module organization, key abstractions, invariants, and verification/test methodology (`sections/04_documented_code.tex`).
5. **Manual** — Build prerequisites, CLI commands, 3-node cluster startup, and failover/benchmark demonstration instructions (`sections/05_manual.tex`).
6. **Conclusions** — Key findings, platform and model bounds, and future work (`sections/06_conclusion.tex`).
7. **References** — Peer-reviewed distributed systems and Raft literature (`research-library.bib`).

---

## 3. Prose, Abstraction, and Empirical Honesty Rules

* **Plain English Only (No Internal Codes):** Never include internal project milestone or task codes (such as `m07-t01`, `m07-t02`, `m05-t03`, `m06-t03`, `m04-t03`) or opaque internal test/scenario IDs (`F01`–`F17`, `B1`–`B4`, `R1`–`R7`, `G1`–`G5`, `LIVE-01`) without plain-English names and full explanations. Describe every experiment, guarantee, and baseline in clear, self-contained technical English.
* **Reader Has No Codebase Access:** Write as if the reader does **not** have direct access to the repository. Do not cite internal file paths (`docs/milestones/...`, `src/...`) as substitutes for explanation; explain the algorithms, protocols, data structures, and results directly in the text, diagrams, and tables.
* **Empirical Honesty & Platform Qualifications:**
  * **Safety, Determinism, Recovery, Idempotency, Conditional Liveness:** Verified across 16 non-snapshot fault-injection scenarios and offline common-index digest verification ($\Delta D = 0$). Log compaction / snapshot installation (`InstallSnapshot`) and formal TLA+/TLC model checking are deferred out of scope.
  * **Crash Durability Qualification:** On macOS (`Darwin 25.6.0`, `Apple M5 Pro`), crash-recovery protocol tests pass using `F_FULLFSYNC`, but physical media durability is **not** claimed on macOS (`non-durable`); full physical crash-durability certification requires Linux `fdatasync` with verified write-cache flushing.
  * **Explicit Non-Claims:** Do not claim high-frequency trading (HFT) or kernel-bypass latency, network-level "exactly-once delivery" (the system provides **effectively-once logical execution** via client idempotency keys), dynamic cluster membership, or Linux `perf` hardware counters.

---

## 4. Manuscript File Layout

```text
report/
├── Photinakis_Andrew_Report.tex          # Master IEEEtran document
├── Makefile                              # latexmk build driver (outputs to build/)
├── IEEEtran.cls / IEEEtran.bst           # Official IEEE conference class & BibTeX style
├── IEEEabrv.bib                          # Standard IEEE journal/conference abbreviations
├── research-library.bib                  # Raft & distributed systems BibTeX database
├── research-library-index.md             # Mapping from ../docs/research/ to BibTeX keys
├── artifacts/
│   └── Project_ReportGuidelines&GradingRubric.pdf
├── sections/
│   ├── 00_abstract.tex                   # Self-contained abstract
│   ├── 01_introduction.tex               # Introduction & project overview (Readme)
│   ├── 02_algorithms_and_design.tex      # Algorithms, architecture, block & state diagrams
│   ├── 03_results.tex                    # Correctness & performance evaluation results
│   ├── 04_documented_code.tex            # Code organization, APIs, invariants, testing
│   ├── 05_manual.tex                     # Build, CLI, and cluster operation manual
│   └── 06_conclusion.tex                 # Conclusions, limitations, and future work
└── build/
    └── Photinakis_Andrew_Report/         # Compiled PDF, .log, .blg, .bbl (gitignored)
```

---

## 5. Formatting & Verification

* **Document Class:** Preserve `\documentclass[conference, letterpaper]{IEEEtran}`. Do **not** load `geometry`, `titlesec`, `biblatex`, or `biber`.
* **Bibliography Order:** Preserve `\bibliographystyle{IEEEtran}` and `\bibliography{IEEEabrv,research-library}`.
* **Zero Margin Spills:** Zero `Overfull \hbox` warnings allowed. Wrap long identifiers in `\texttt{...}` with `\allowbreak` as needed. Place table captions above `\begin{tabular}` / `\begin{tabularx}` and use `[!t]` float placement.
* **Build & Verify:**
  ```bash
  make -C report
  python3 .agents/skills/dtl-latex-report/scripts/verify_paper.py --build
  ```
