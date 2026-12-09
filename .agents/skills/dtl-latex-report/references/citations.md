# Citation Mapping & Bibliography Rules

Read `latex-papers/draft/ref.bib` and the course rubric before modifying citations.

## Canonical Bibliography Mapping

All citations must link directly to verified entries in [ `latex-papers/draft/ref.bib` ](file:///Users/acphotinakis/dev/distributed_training_of_llms/latex-papers/draft/ref.bib).

The paper relies on 4 approved, high-impact peer-reviewed works:

| BibTeX Key | Source | Role in Paper |
| :--- | :--- | :--- |
| `Zhu_2025` | Mist (EuroSys '25, ACM) | Primary Systems Focus 1: Intra-cluster memory-parallelism co-optimization, 4-stream scheduling, symbolic meta-devices, hierarchical auto-tuning. |
| `ParallelGradientComputationandSynchronization` | PGCS (IEEE TNSE '26) | Primary Systems Focus 2: Cross-datacenter WAN training, alternating expert schedule, two-stage hierarchical PS/worker sync, BLP spanning trees. |
| `duan2024efficienttraininglargelanguage` | Duan et al. (Survey 2024) | Baseline Survey 1: Taxonomy of distributed LLM pretraining infrastructures, hardware bottlenecks, LLaMA-3.1 405B production stats. |
| `ZENG2025100174` | Zeng et al. (NLP Journal '25) | Baseline Survey 2: Distributed training survey, ZeRO state partitioning taxonomy, analytical $1.5\times$ ZeRO-3 communication overhead derivation. |

## Strict Rules on Citations

1. **No Raw AI Citation Brackets**:
   - Never output `[cite: 1]` , `[cite: X]` , or bracketed numbers directly into the LaTeX text.
   - All references must use valid LaTeX `\cite{key}` tags.
2. **BibTeX Compilation**:
   - Recompile BibTeX after adding or updating citations:
   

```bash
   cd latex-papers/draft && bibtex paper
   ```

   - Check `paper.blg` for warnings like `Warning--I didn't find a database entry for ...` .
3. **No Fabricated References**:
   - Do not invent citation keys, author names, or paper titles.
   - Maintain the syllabus requirement of 3 to 5 deeply analyzed articles.

## The following are VERY important

1. DO NOT copy and paste from another source (papers, textbooks, Internet sources, another student’s written material, lecture notes, slides, etc.).
   1. If you cannot change authors statements (proofs, lemmas etc.); place such statements in quotes. But there should be no more than 2 such instances in the paper.
2. We must cite appropriate references. When you read papers, pay attention to how authors cite other authors’ work.
3. Copy and paste is tantamount to stealing in academics. Do NOT submit copied material for grading. If you do, this it will be treated as case of “Academic Integrity Violation”.
4. This term paper is not your original paper (meaning you are reporting your original work). Most of the material will be from the three articles you have read, but the writing in the term paper must be yours.
