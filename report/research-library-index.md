# Research Library Citation Index

This index maps the distributed-systems literature stored under `docs/research/` to the canonical BibTeX keys in `report/research-library.bib`. Preserve these citation keys when drafting or revising `report/sections/*.tex`.

## Source PDF to Citation Key

| Source File (`docs/research/`) | Extracted Markdown (`docs/research/markdown/`) | BibTeX Key | Summary / Role in Report |
| :--- | :--- | :--- | :--- |
| `ongaro2014-raft.pdf` | — | `Ongaro2014Raft` | Ongaro & Ousterhout (USENIX ATC '14): Core Raft consensus algorithm, leader election, log replication, and safety properties. |
| `ongaro2014-thesis.pdf` | `ongaro2014-thesis.md` | `Ongaro2014Thesis` | Ongaro (Stanford PhD Thesis, 2014): Extended Raft specification, linearizable client interaction, and idempotent session tracking. |
| `schneider1990-rsm.pdf` | `schneider1990-rsm.md` | `Schneider1990RSM` | Schneider (ACM Computing Surveys '90): Replicated State Machine (RSM) foundations, deterministic execution, and agreement/order invariants. |
| `gjengset2016-raft-guide.pdf` | `gjengset2016-raft-guide.md` | `Gjengset2016Raft` | Gjengset (2016): Practical Raft implementation pitfalls, term/index edge cases, persistence ordering, and log-matching subtleties. |
| `paxos-vs-raft.pdf` | `paxos-vs-raft.md` | `HowardPaxosRaft` | Howard (University of Cambridge): Comparative analysis of Paxos vs. Raft leader election and log-up-to-date constraints. |
| `tidb-raft-htap.pdf` | `tidb-raft-htap.md` | `Huang2020TiDB` | Huang et al. (PVLDB '20): Production Raft-backed replicated state machine architecture (TiDB/TiKV). |

## Using This Bibliography

`Photinakis_Andrew_Report.tex` uses `IEEEtran` with BibTeX:

```latex
\bibliographystyle{IEEEtran}
\bibliography{IEEEabrv,research-library}
```

Example in-text citations:

```latex
\cite{Ongaro2014Raft,Schneider1990RSM}
\cite{Ongaro2014Thesis,Gjengset2016Raft}
\cite{HowardPaxosRaft,Huang2020TiDB}
```

Cite each source where it directly supports a claim or design rationale. Do not fabricate citation keys or paste raw `[cite: X]` markers.
