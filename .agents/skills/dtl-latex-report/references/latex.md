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
1. **Introduction (including Readme)**: Project motivation, distributed computing focus (consensus, consistency, fault-tolerance), and `README.md` overview (`sections/01_introduction.tex`).
2. **Outline of Algorithms and Programs**:
   - Algorithms/methods: Raft core (`RaftCore`, leader election, replication, `F_FULLFSYNC`/WAL durability) and deterministic CLOB/portfolio state machine (`sections/02_architecture.tex`).
   - Block diagrams / state diagrams: System architecture, Raft state transitions, and sequence flow (e.g., adapted from `docs/specs/sequence-diagram.mmd`).
3. **Results**: Correctness campaign (`F01`–`F16` PASS, `F17` DEFERRED, `check-digest-history` $\Delta D = 0$) and performance baselines (`B1`–`B4`) (`sections/03_evaluation.tex`).
4. **Documented Code & Manual**: Pure-core vs. I/O module structure, key APIs/invariants, build/CLI/cluster demo instructions (`README.md`, `docs/demo.md`) (`sections/02_architecture.tex` / `sections/04_discussion.tex` or dedicated subsections).
5. **Conclusions & References**: Synthesis, limitations, and BibTeX references (`sections/05_related_work.tex`, `sections/06_conclusion.tex`).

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
