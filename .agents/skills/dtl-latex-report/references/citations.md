# Citation Mapping & Bibliography Rules

Read `report/research-library.bib` and `docs/research/` before modifying citations.

## Bibliography State & Primary Literature

All citations in `report/Photinakis_Andrew_Report.tex` and `report/sections/*.tex` must reference verified entries in `report/research-library.bib` (loaded via `\bibliography{IEEEabrv,research-library}`) and mapped in `report/research-library-index.md`:

| BibTeX Key | Local Source (`docs/research/`) | Subject / Role in Report |
| :--- | :--- | :--- |
| `Ongaro2014Raft` | `ongaro2014-raft.pdf` | Ongaro & Ousterhout (USENIX ATC '14): Core Raft consensus algorithm, leader election, log replication, and safety properties. |
| `Ongaro2014Thesis` | `ongaro2014-thesis.pdf` | Ongaro (Stanford PhD Thesis, 2014): Extended Raft specification, linearizable client interaction, and idempotent session tracking. |
| `Schneider1990RSM` | `schneider1990-rsm.pdf` | Schneider (ACM Computing Surveys '90): Replicated State Machine (RSM) foundations, deterministic execution, and agreement/order invariants. |
| `Gjengset2016Raft` | `gjengset2016-raft-guide.pdf` | Gjengset (2016): Practical Raft implementation pitfalls, term/index edge cases, persistence ordering, and log-matching subtleties. |
| `HowardPaxosRaft` | `paxos-vs-raft.pdf` | Howard (University of Cambridge): Comparative analysis of Paxos vs. Raft leader election and log-up-to-date constraints. |
| `Huang2020TiDB` | `tidb-raft-htap.pdf` | Huang et al. (PVLDB '20): Production Raft-backed replicated state machine architecture (TiDB/TiKV). |

## Strict Rules on Citations

1. **No Raw AI Citation Brackets**:
   - Never output `[cite: 1]`, `[cite: X]`, or bare bracketed numbers in LaTeX text.
   - All references must use valid LaTeX `\cite{key}` tags.
2. **BibTeX Compilation Order**:
   - Preserve `\bibliographystyle{IEEEtran}` and `\bibliography{IEEEabrv,research-library}` (`IEEEabrv` must precede `research-library`).
   - Check `report/build/Photinakis_Andrew_Report/Photinakis_Andrew_Report.blg` for warnings such as `Warning--I didn't find a database entry for ...`.
3. **No Fabricated References**:
   - Do not invent citation keys, author names, DOIs, or paper titles. Verify metadata against the PDFs/markdown in `docs/research/`.
4. **Academic Integrity**:
   - Do not copy and paste prose from papers, slides, or external sources. Summarize and synthesize in your own words; if quoting a short formal definition or theorem, enclose it in quotation marks and cite the exact source.
