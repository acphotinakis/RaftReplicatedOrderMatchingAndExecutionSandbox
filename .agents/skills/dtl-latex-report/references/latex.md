# IEEEtran Single-Column Layout & LaTeX Guidelines

Read root `AGENTS.md` and `latex-papers/draft/paper.tex` before modifying layout or styling.

## Document Configuration

Preserve the course rubric document class:

```latex
\documentclass[11pt,journal,compsoc,onecolumn]{IEEEtran}
\bibliographystyle{IEEEtran}
\bibliography{ref}
```

* **Format**: Single-column (`onecolumn`), 11pt font, IEEEtran journal style.
* **Forbidden Packages**: Do not add `geometry`,  `titlesec`,  `biblatex`, or `biber`.
* **Structural Sections**: Use standard IEEE `\section{...}` and `\subsection{...}`. Never use chapters or book/report classes.

## Page Budget & Margin Rules

1. **6–8 Page Budget**:
   - The paper must strictly compile to **6 to 8 pages**. Currently pinned at **8.0 pages**.
   - Spilling onto Page 9 is a critical failure.
   - Abstract (6–8 lines) and Conclusion (6–8 lines) must remain concise.
2. **Zero Overfull `\hbox` Margin Violations**:
   - In single-column format, compound words ( `Megatron-LM` ) or monospace collective tokens ( `\texttt{ReduceScatter}` ) easily push past the right margin.
   - Always wrap slashes or long identifiers with `\allowbreak` (e.g., `\texttt{ReduceScatter}/\allowbreak\texttt{AllGather}` ).
   - Check margins immediately with:

     

```bash
     grep "Overfull \\\\hbox" latex-papers/draft/paper.log || true
     ```

## Tables & Floats

* Use `tabularx` with `\small` and `\renewcommand{\arraystretch}{1.15}` to maintain compact vertical height.
* Place table captions above tables.
* Keep table notes compact using `\multicolumn{...}{l}{\footnotesize ...}`.
* Ensure large tables don't get deferred past Section 5; Table VII must sit snugly on Page 8 above the Conclusion.

## Compilation Pipeline

Execute commands from `latex-papers/draft/` :

```bash
pdflatex -interaction=nonstopmode paper.tex
bibtex paper
pdflatex -interaction=nonstopmode paper.tex
pdflatex -interaction=nonstopmode paper.tex
```

Artifacts to inspect:
* `paper.pdf`: Target PDF.
* `paper.log`: Build log; verify `Output written on paper.pdf (8 pages)` and zero overfull warnings.
* `paper.blg` & `paper.bbl`: BibTeX logs; ensure zero unresolved citations or missing entries.

## Formats specific to the paper

Title: You may have a more specific title to reflect the content covered in the papers you read. The length of the title should be 10 to15 words in length. The title should attract the attention of the reader and at the same time it should not be misleading.

Abstract: The abstract of your term paper is an abstract of the contents in the rest of the paper. The abstract should be comprehensible to a layperson in computer science. Anyone who reads the abstract should be able to visualize what is in the rest of the paper at a high level. The abstract should be self-contained.

Introduction: This section introduces the reader to the –
* topics discussed in the term paper; 
* problems addressed; and
* term paper itself.

Literature Review: Compare and contrast the work presented in the research articles you have read.

Critique, Scope and Discussion: This is one section where your comprehension andcreativity can be demonstrated. Here, you can criticize the work presented in the three papers. You are free to compare contributions in the three papers and beyond. Your criticism should be justified. For example, if you say ‘scheme A is not scalable’, you should back up your statement with justification. You can use more than 2 pages if you need to however, every sentence should be carefully crafted.

Conclusion: Conclude the term paper in your own words. This is not a summary of the conclusions in papers you have read.

References: Provide complete citation for each of the references (3 papers of focus plus others (optional)).
