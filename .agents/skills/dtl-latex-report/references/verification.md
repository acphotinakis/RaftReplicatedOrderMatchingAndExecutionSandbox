# Verification and Honest Acceptance

Use `scripts/verify_paper.py` from the loaded skill directory with Python 3.11+. The script automatically locates `latex-papers/draft/paper.tex` and runs static analysis and build audits.

## Verification Commands

```bash
# Automated source check + compilation + log inspection
python3 .agents/skills/dtl-latex-report/scripts/verify_paper.py --build

# Inspect existing build artifacts and source structure
python3 .agents/skills/dtl-latex-report/scripts/verify_paper.py

# Source-only diagnostic check (fast)
python3 .agents/skills/dtl-latex-report/scripts/verify_paper.py --source-only

# Machine-readable JSON output
python3 .agents/skills/dtl-latex-report/scripts/verify_paper.py --json

# Run verifier unit test suite
python3 .agents/skills/dtl-latex-report/scripts/test_verify_paper.py
```

## Acceptance Criteria (Hard Failures)

The verifier strictly enforces the following gates:

1. **Page Budget Enforcement**:
   - `paper.log` must record between **6 and 8 pages** (`Output written on paper.pdf (8 pages, ...)`).
   - Any document exceeding 8 pages or falling below 6 pages triggers an immediate error.
2. **Margin Compliance**:
   - Zero overfull `\hbox` warnings are permitted in `paper.log`.
3. **Citation & Reference Resolution**:
   - All `\cite{...}` keys must exist in `latex-papers/draft/ref.bib`.
   - All `\ref{...}` / `\eqref{...}` keys must map to active `\label{...}` declarations.
   - Zero undefined references or citations in `paper.log` or `paper.blg`.
4. **No Unrendered Markers**:
   - Zero raw citation markers (`[cite: 1]`, `[cite: X]`).
   - Zero debt tokens (`TODO`, `XXX`, `PLACEHOLDER_`, `[CLAIM NEEDS EVIDENCE]`).
5. **Document Class Preservation**:
   - Must use `\documentclass[11pt,journal,compsoc,onecolumn]{IEEEtran}`.
