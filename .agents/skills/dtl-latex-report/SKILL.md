---
name: dtl-latex-report
description: Draft, revise, cite, and verify the Distributed Training of LLMs IEEEtran term paper using its mapped bibliography and systems evidence. Strictly respects root AGENTS.md: 6–8 page budget, rubric section headings, single-column margins, and citation integrity.
metadata:
  upstream: witold-andelie/claude-latex-paper-skill
  upstream-revision: 88e82d660d2201fe4bb2eb27959dbdbf4ff8437c
---

# DTL LaTeX Report Skill

Work on the CSCI 652 Distributed Training of Large Language Models term paper, strictly adhering to the root [AGENTS.md](file:///Users/acphotinakis/dev/distributed_training_of_llms/AGENTS.md). Resolve all project paths from the repository root: `/Users/acphotinakis/dev/distributed_training_of_llms/`.

## Required Context

Always read root `AGENTS.md` before making edits or running verification. Key project files:

- `AGENTS.md`: Root operating contract (page budget, headings, commands, boundaries).
- `latex-papers/draft/paper.tex`: The **active working draft** lane. Do not touch `latex-papers/final/` unless explicitly instructed.
- `latex-papers/draft/ref.bib`: Canonical BibTeX bibliography.
- `artifacts/overview/CSCI 652 Term Paper.pdf`: Official course rubric and grading criteria.
- `Presentation/`: Final presentation slides and structured speaker notes.
- `papers/`: Primary research papers (Mist, PGCS) and surveys (Duan et al., Zeng et al.).
- `notes/`: Structured technical reading notes and synthesized reports.

## Non-Negotiable Project Invariants (from AGENTS.md)

1. **Strict Page Budget**: Paper must compile to **strictly 6 to 8 pages** in 11pt single-column format (`\documentclass[11pt,journal,compsoc,onecolumn]{IEEEtran}`). Currently pinned at exactly 8.0 pages. Never allow spillover onto Page 9.
2. **Exact Rubric Section Headings**:
   - `\section{Introduction}` (~1.0 to 1.2 pages)
   - `\section{Review of Parallelization Methods}` (~2.5 to 3.0 pages)
   - `\section{Summaries of Techniques/Methodologies}` (~1.5 to 2.0 pages)
   - `\section{Scope, critique and challenges}` (~1.5 pages)
   - `\section{Conclusion}` (Strictly 6 to 8 lines)
   - `References` (Sitting on Page 8 beneath Conclusion)
3. **Zero Margin Spills**: 0 overfull `\hbox` warnings allowed. Wrap code tokens with `\allowbreak` and format tables with `\small` and `\renewcommand{\arraystretch}{1.15}`.
4. **Citation Format**: Never output raw bracket strings like `[cite: X]`. All citations must use `\cite{...}` referencing `latex-papers/draft/ref.bib`.
5. **Subject Focus**: Deep systems perspective on 5D parallelism ($DP \times TP \times PP \times SP \times EP$), Mist (EuroSys '25), and PGCS (IEEE TNSE '26). Out of scope: model training quality, fine-tuning, inference, federated learning.

## Roles & Responsibilities

- **Implementer**: Apply authorized text, math, table, or citation changes inside `latex-papers/draft/paper.tex`. Preserve exact technical metrics and existing keys.
- **Reviewer**: Audit prose, sources, citations, margin boxes, and page budget without editing code. Return structured findings.
- **Verifier**: Run the compilation pipeline and automated verification scanner (`verify_paper.py`), checking for page count, overfull boxes, and build logs.
- **Orchestrator**: Coordinate multi-step revisions while verifying compliance at every stage.

## Work and Verification Procedure

1. **Context & Diff Inspection**: Inspect the requested section against root `AGENTS.md`. Consult:
   - [evidence-map.md](references/evidence-map.md) for empirical metrics and claims.
   - [citations.md](references/citations.md) for BibTeX keys and literature mapping.
   - [style.md](references/style.md) for academic prose standards.
   - [latex.md](references/latex.md) for IEEEtran layout and margin constraints.
2. **Execute Edits**: Make focused modifications to `latex-papers/draft/paper.tex`. Avoid unnecessary filler that threatens the 8-page limit.
3. **Automated Verification**: From workspace root, run:
   ```bash
   python3 .agents/skills/dtl-latex-report/scripts/verify_paper.py --build
   ```
   Or run the direct compilation commands from `AGENTS.md`:
   ```bash
   cd latex-papers/draft && pdflatex -interaction=nonstopmode paper.tex && bibtex paper && pdflatex -interaction=nonstopmode paper.tex
   ```
4. **Audit Acceptance**:
   - Check page count: `grep "Output written on" latex-papers/draft/paper.log` (must be 6 to 8 pages).
   - Check margins: `grep "Overfull \\\\hbox" latex-papers/draft/paper.log || true` (must be 0 overfull boxes).
   - Verify all citations resolve without undefined warnings in `paper.log` or `paper.blg`.
