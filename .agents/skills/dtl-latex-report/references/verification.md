# Verification and Honest Acceptance

Use `scripts/verify_paper.py` from `.agents/skills/dtl-latex-report/` with Python 3.11+. The script automatically locates `report/Photinakis_Andrew_Report.tex` and runs static analysis and build audits.

## Verification Commands

```bash
# Automated source check + compilation (make -C report) + log inspection
python3 .agents/skills/dtl-latex-report/scripts/verify_paper.py --build

# Inspect existing build artifacts and source structure
python3 .agents/skills/dtl-latex-report/scripts/verify_paper.py

# Source-only diagnostic check (fast, not final acceptance)
python3 .agents/skills/dtl-latex-report/scripts/verify_paper.py --source-only

# Machine-readable JSON output
python3 .agents/skills/dtl-latex-report/scripts/verify_paper.py --json

# Run verifier unit test suite
python3 .agents/skills/dtl-latex-report/scripts/test_verify_paper.py
```

## Acceptance Criteria (Hard Failures)

The verifier enforces the following gates:

1. **Document Class & Packages**:
   - Entry file must use `\documentclass[conference, letterpaper]{IEEEtran}`.
   - Forbidden packages (`geometry`, `titlesec`, `biblatex`, `biber`) and `\chapter` commands are rejected.
2. **Bibliography Order & Resolution**:
   - Must declare `\bibliographystyle{IEEEtran}` and `\bibliography{IEEEabrv,research-library}` with `IEEEabrv` first.
   - All `\cite{...}` keys must exist in loaded `.bib` files; zero undefined citations or BibTeX errors in `.blg`.
3. **Cross-References & Labels**:
   - All `\ref{...}` / `\eqref{...}` / `\autoref{...}` / `\cref{...}` keys must map to active, unique `\label{...}` declarations.
4. **Zero Overfull Margin Violations**:
   - Zero `Overfull \hbox` warnings are permitted in `Photinakis_Andrew_Report.log`.
5. **No Unrendered Markers**:
   - Zero raw citation markers (`[cite: 1]`, `[cite: X]`).
   - Zero debt tokens (`TODO`, `XXX`, `PLACEHOLDER_`, `[CLAIM NEEDS EVIDENCE]`).
6. **Fresh Build Artifacts**:
   - `report/build/Photinakis_Andrew_Report/Photinakis_Andrew_Report.pdf`, `.log`, `.blg`, and `.bbl` must exist and be newer than all `.tex`, `.bib`, and `.fls`-tracked dependencies.
