# IEEEtran Conference Layout & LaTeX Guidelines

Read `report/Photinakis_Andrew_Report.tex`, `report/Makefile`, and `report/artifacts/Project_ReportGuidelines&GradingRubric.pdf` before modifying layout or styling.

## Document Configuration

Preserve the IEEEtran conference document class and bibliography setup in `report/Photinakis_Andrew_Report.tex`:

```latex
\documentclass[conference, letterpaper]{IEEEtran}
...
\bibliographystyle{IEEEtran}
\bibliography{IEEEabrv,research-library}
```

* **Format**: Two-column (`conference, letterpaper`), `IEEEtran` style.
* **Forbidden Packages**: Do not add `geometry`, `titlesec`, `biblatex`, or `biber`. `IEEEtran` natively controls margins, column gutters, and section typography.
* **Structural Sections**: Use standard `\section{...}` and `\subsection{...}` inside modular `report/sections/*.tex` files. Never use `\chapter` or `book`/`report` classes.

## CSCI 652 Rubric Mapping

`report/artifacts/Project_ReportGuidelines&GradingRubric.pdf` requires the report to include:
1. **Introduction (including Readme)**: Project motivation, distributed computing focus (consensus, consistency, fault-tolerance), and self-contained project overview (`sections/01_introduction.tex`).
2. **Outline of Algorithms and Programs**:
   - Algorithms/methods: Raft leader election, log replication, WAL durability, deterministic CLOB matching, and integer-only portfolio accounting (`sections/02_algorithms_and_design.tex`).
   - Block diagrams / state diagrams: System architecture, Raft server state transitions, and client-to-commit sequence flow (`sections/02_algorithms_and_design.tex`).
3. **Results**: Fault-injection correctness evaluation, deterministic state parity ($\Delta D = 0$), and controlled performance baselines (`sections/03_results.tex`).
4. **Documented Code**: Self-contained module/crate guide, pure-core invariants, key types, and verification methodology (`sections/04_documented_code.tex`).
5. **Manual**: Build prerequisites, CLI usage, and 3-node cluster demonstration steps (`sections/05_manual.tex`).
6. **Conclusions & References**: Synthesis, platform/model limitations, future work, and BibTeX references (`sections/06_conclusion.tex`, `research-library.bib`).

## Margin Rules, Tables & Floats

* **Zero Overfull `\hbox` Margin Violations**:
  - In two-column `IEEEtran`, long Rust identifiers (`RequestVoteResponse`, `F_FULLFSYNC`, `check-digest-history`), file paths, or CLI flags easily overflow column margins.
  - Insert `\allowbreak` at underscores/slashes/hyphens inside `\texttt{...}` where needed.
  - Check margins in `report/build/Photinakis_Andrew_Report/Photinakis_Andrew_Report.log`.
* **Tables**:
  - Place `\caption{...}` and `\label{...}` **above** `\begin{tabular}` or `\begin{tabularx}`.
  - Use `booktabs` (`\toprule`, `\midrule`, `\bottomrule`) and `tabularx` with `\small` where columns are dense.
* **Floats**:
  - Use top placement specifiers (`[!t]`): `\begin{table}[!t]`, `\begin{table*}[!t]`, `\begin{figure}[!t]`, `\begin{figure*}[!t]`. Avoid `[h]`.

## Compilation Pipeline

Execute `make` inside `report/` (or `make -C report` from the repository root):

```bash
make -C report
```

`report/Makefile` invokes `latexmk -g -pdf -interaction=nonstopmode -halt-on-error -file-line-error -outdir=build/Photinakis_Andrew_Report Photinakis_Andrew_Report.tex`.

Artifacts to inspect under `report/build/Photinakis_Andrew_Report/`:
* `Photinakis_Andrew_Report.pdf`: Target compiled PDF.
* `Photinakis_Andrew_Report.log`: Verify zero `Overfull \hbox`, zero `LaTeX Error`, and zero undefined references.
* `Photinakis_Andrew_Report.blg` & `.bbl`: Verify zero BibTeX errors or missing keys.
