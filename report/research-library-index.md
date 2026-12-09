# Research-library citation index

27 local source PDFs map to 26 distinct works. The report library currently contains 27 entries: those 26 works plus the additional `Patel2025` entry. Use the existing `research-library.bib` and preserve its keys.

The two Amico PDFs are preprint/conference versions of the same work, with different titles; both map to `Amico2023`. Do not count them as separate contributions. The previous PDF count was a file count, not a count of distinct scholarly works.

Published versions are used where verified. OpenQASM, the CLOPS white paper, and the 2026 language survey are represented as arXiv preprints. Preprint years follow initial submission; local version dates can be later. Wack's arXiv metadata says 'Quality, Speed, and Scale'; the local PDF heading orders those words differently.

QASMBench's published year is 2023 according to its institutional publication record, despite older repository citation examples using 2022. Source: https://www.pnnl.gov/publications/qasmbench-low-level-quantum-benchmark-suite-nisq-evaluation-and-simulation

Metadata was checked against local extracted papers and arXiv/publisher/author-institution records. Some publisher endpoints (IEEE, ACM, MDPI) refused direct access; their fields were cross-checked against the available local paper, existing report reference, arXiv record, or institutional record. No missing page range was guessed.

## Source PDF to citation key

| Source PDF under research/sources/ | Citation key | Metadata source |
|---|---|---|
| 1707.03429v2.pdf | `Cross2017OpenQASM` | [Record](https://arxiv.org/abs/1707.03429) |
| 1811.12926v2.pdf | `Cross2019QuantumVolume` | [Record](https://doi.org/10.1103/PhysRevA.100.032328) |
| 2003.1201189.pdf | `Sim2003Benchmarking` | [Record](https://doi.org/10.1109/ICSE.2003.1201189) |
| 2005.13018v3.pdf | `Li2023QASMBench` | [Record](https://arxiv.org/abs/2005.13018) |
| 2008.11294v2.pdf | `Proctor2022Capabilities` | [Record](https://doi.org/10.1038/s41567-021-01409-7) |
| 2011.04149v2.pdf | `Babbush2021Speedups` | [Record](https://doi.org/10.1103/PRXQuantum.2.010103) |
| 2011.05942v4.pdf | `Koczor2021ErrorSuppression` | [Record](https://doi.org/10.1103/PhysRevX.11.031057) |
| 2109.04457v5.pdf | `Takagi2022MitigationLimits` | [Record](https://doi.org/10.1038/s41534-022-00618-z) |
| 2110.03137v3.pdf | `Lubinski2023` | [Record](https://doi.org/10.1109/TQE.2023.3253761) |
| 2110.14108v2.pdf | `Wack2021CLOPS` | [Record](https://arxiv.org/abs/2110.14108) |
| 2112.09853v2.pdf | `Proctor2022MirrorCircuits` | [Record](https://doi.org/10.1103/PhysRevLett.129.150502) |
| 2202.03028.pdf | `Finzgar2022QUARK` | [Record](https://doi.org/10.1109/QCE53715.2022.00042) |
| 2202.11045v3.pdf | `Tomesh2022SupermarQ` | [Record](https://arxiv.org/abs/2202.11045) |
| 2204.01529v1.pdf | `Dasgupta2022Reproducibility` | [Record](https://doi.org/10.3390/e24020244) |
| 2204.13719v3.pdf | `Quetschlich2023` | [Record](https://doi.org/10.22331/q-2023-07-20-1062) |
| 2209.15512v2.pdf | `Nation2023SystemVariability` | [Record](https://doi.org/10.1103/PRXQuantum.4.010327) |
| 2210.00921v3.pdf | `Cai2023ErrorMitigation` | [Record](https://doi.org/10.1103/RevModPhys.95.045005) |
| 2303.02108v1.pdf | `Amico2023` | [Record](https://arxiv.org/abs/2303.02108) |
| 2407.08828v2.pdf | `Proctor2025Benchmarking` | [Record](https://doi.org/10.1038/s42254-024-00796-z) |
| 2407.10941v4.pdf | `Acuaviva2026Benchmarking` | [Record](https://doi.org/10.1088/2058-9565/ae4269) |
| 2606.26254v1.pdf | `Do2026Languages` | [Record](https://arxiv.org/abs/2606.26254) |
| 978-3-642-10424-4_3.pdf | `Huppler2009Benchmark` | [Record](https://doi.org/10.1007/978-3-642-10424-4_3) |
| 9809071v2.pdf | `Viola1999Decoupling` | [Record](https://doi.org/10.1103/PhysRevLett.82.2417) |
| Defining Best Practices for Quantum Benchmarks.pdf | `Amico2023` | [Record](https://doi.org/10.1109/QCE57702.2023.00084) |
| entropy-24-01467.pdf | `Wang2022SoK` | [Record](https://doi.org/10.3390/e24101467) |
| HowToBuildABenchmark.pdf | `Kistowski2015` | [Record](https://doi.org/10.1145/2668930.2688819) |
| Re-examining the quantum volume test- Ideal distributions, compiler optimizations, confidence intervals, and scalable resource estimations.pdf | `Baldwin2022QuantumVolume` | [Record](https://doi.org/10.22331/q-2022-05-09-707) |

## Using this bibliography

The active `main.tex` already uses IEEEtran with BibTeX. Preserve this existing setup; do not migrate it back to inline references or to biblatex/Biber:

```latex
\bibliographystyle{IEEEtran}
\bibliography{IEEEabrv,research-library}
```

Example in-text citations:

```latex
\cite{Kistowski2015,Amico2023}
\cite{Quetschlich2023,Tomesh2022SupermarQ,Li2023QASMBench}
\cite{Wack2021CLOPS,Proctor2022MirrorCircuits,Cai2023ErrorMitigation}
```

Only cited entries appear by default. For a separate complete library listing, use `\nocite{*}`. Do not automatically cite all papers in the research report; cite each where it supports a claim.

The current report also cites `Patel2025`, which is already present in `research-library.bib` with arXiv identifier `2510.08469`. It is not one of the 27 mapped local source PDFs. Preserve the entry and verify the actual paper when evaluating a new or disputed claim; this inventory update does not re-certify its metadata or scientific claims. Existing keys Kistowski2015, Amico2023, Quetschlich2023, and Lubinski2023 remain unchanged.

This index documents library membership and source mapping. It does not imply that every library entry is cited or that every report claim has passed an independent evidence review.

