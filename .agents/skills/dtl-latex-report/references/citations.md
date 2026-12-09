# Citation Mapping & Bibliography Rules

Read `report/research-library.bib` and `docs/research/` before modifying citations.

## Bibliography State & Primary Literature

All citations in `report/Photinakis_Andrew_Report.tex` and `report/sections/*.tex` must reference verified entries in `report/research-library.bib` (loaded via `\bibliography{IEEEabrv,research-library}`).

> [!IMPORTANT]
> `report/research-library.bib` currently contains legacy template entries from an earlier project. Before citing Raft/RSM sources in `report/sections/*.tex`, add verified BibTeX entries for the repository's distributed-systems literature in `docs/research/`:

| Local Source in `docs/research/` | Extracted Markdown | Subject / Role in Report |
| :--- | :--- | :--- |
| `docs/research/ongaro2014-raft.pdf` | — | Ongaro & Ousterhout (USENIX ATC '14): Raft consensus algorithm (leader election, log replication, safety invariants `R1`–`R7`). |
| `docs/research/ongaro2014-thesis.pdf` | `docs/research/markdown/ongaro2014-thesis.md` | Ongaro (2014 PhD Thesis): Extended Raft specification, cluster membership, log compaction, linearizability, client session semantics. |
| `docs/research/schneider1990-rsm.pdf` | `docs/research/markdown/schneider1990-rsm.md` | Schneider (ACM Computing Surveys '90): Replicated State Machine (RSM) approach, determinism, agreement, and order invariants. |
| `docs/research/gjengset2016-raft-guide.pdf` | `docs/research/markdown/gjengset2016-raft-guide.md` | Gjengset (MIT 6.824 guide): Practical Raft implementation pitfalls, term/index edge cases, persistence ordering. |
| `docs/research/paxos-vs-raft.pdf` | `docs/research/markdown/paxos-vs-raft.md` | Howard et al.: Comparative analysis of Paxos vs. Raft leader election and replication semantics. |
| `docs/research/tidb-raft-htap.pdf` | `docs/research/markdown/tidb-raft-htap.md` | Huang et al. (VLDB '20): Production Raft-backed state machine architecture (TiDB/TiKV). |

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
