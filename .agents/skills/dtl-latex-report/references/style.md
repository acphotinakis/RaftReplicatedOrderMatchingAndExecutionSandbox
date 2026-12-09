# Academic Technical Prose Style Guidelines

Adopt the style of peer-reviewed distributed systems research (e.g., EuroSys, OSDI, IEEE TNSE).

## Precision & Scientific Integrity

1. **Retain Technical Precision**:
   - Use precise systems terminology: High Bandwidth Memory (HBM), collective communication primitives (\texttt{AllReduce}, \texttt{ReduceScatter}, \texttt{AllGather}, \texttt{All-to-All}), pipeline bubbles, tail latency stragglers, Model FLOPs Utilization (MFU), Bulk Synchronous Parallelism (BSP).
   - Keep mathematical symbols, Greek letters ($\alpha, \beta, \Phi, \tau, \eta, \epsilon$), and equation derivations exact.
2. **Abstract Requirements**:
   - Length: Strictly **6 to 8 lines** (~70–90 words).
   - Core elements: (1) Problem (Memory-Compute Wall in LLM pretraining), (2) Fundamental 3-way trade-off (compute vs. memory vs. communication), (3) Two representative systems analyzed (Mist and PGCS), and (4) Concluding insight (aligning parallelism with network topology).
   - Never include meta-announcements (e.g., "In Section I we describe...").
3. **Conclusion Requirements**:
   - Length: Strictly **6 to 8 lines**.
   - Conclude with high-level systems synthesis: hardware-software co-design, topology awareness, and future challenges (fault tolerance and adaptive routing).
4. **Lists vs. Continuous Prose**:
   - In single-column format, vertical bullet lists quickly blow through the 8-page budget.
   - Use inline numbered lists (e.g., `(1)...; (2)...; and (3)...`) for multi-item enumerations instead of spaced `\begin{enumerate}` or `\begin{itemize}` where space is tight.
5. **No AI Hallucinations or Fluff**:
   - Never introduce speculative future architectures or unsubstantiated benchmarks.
   - Ground every statement in either the primary research papers (Mist, PGCS) or the baseline surveys.


## Writing Tips

1. Use simple English.
2. Always remember you are writing for someone else to read (just like any producer who makes things for consumers) –quality is important.
3. Do not make spelling errors – do not depend on online spell checks completely. For example, ‘remainder’ and ‘reminder’ are both spelt right, but they have different meanings.
4. Each sentence should be approximately 1 to 1.5 lines.
5. Minimize short sentences (less than half a line).
6. Minimize long sentences (more than 2 lines).
7. Each sentence should be grammatically correct. There should be a smooth flow from one sentence to the next.
8. Know the difference between ‘it’s’ and ‘its’ – ‘it’s’ is short for ‘it is’.
9. Do not overuse adjectives and adverbs.
10. Know when to use the article ‘the’ – pay attention to the use of ‘the’ here.
11. Proofread each sentence in the context of the text around it – there should be a smooth flow.
12. The space available to write is not unlimited. Just like any of us, the reader does not like to read crap. Every sentence should be well crafted and written with the reader in mind.