# DTL Claim-to-Artifact Evidence Map

When editing or citing numbers in `paper.tex`, trace every claim to its authoritative source artifact in the repository. Never fabricate benchmark metrics or extrapolate without qualification.

| Paper Topic / Claim | Primary Empirical Sources in Repo | Key Metrics to Preserve |
| :--- | :--- | :--- |
| **LLaMA-3.1 405B Training Scale** | `papers/Efficient_Training_of_Large_Language_Models_on_Distributed_Infrastructures.pdf` | 30.84M GPU hours, 16,000 H100 GPUs (80GB HBM3), 15+ trillion tokens, 38%--41% MFU. |
| **Enterprise Baseline MFU** | `papers/10.1145:3689031.3717461.pdf` (Mist, EuroSys '25) | 25%--35% MFU on 7B--22B models without memory-parallelism co-optimization. |
| **5D Parallelism Taxonomy** | `notes/generated/`, `Presentation/speaker_notes/` | 5 complementary axes: Data ($DP$), Tensor ($TP$), Pipeline ($PP$), Sequence ($SP$), Expert ($EP$). |
| **Ring AllReduce Scaling Limit** | Section 2.6 in `paper.tex`, `notes/terms.md` | $T_{\text{ring}} = 2(N-1)\alpha + 2(\frac{N-1}{N})\frac{S}{\beta} \to \frac{2S}{\beta} + O(N\alpha)$. Latency $O(N\alpha)$ dominates as $N \to \infty$. |
| **PGCS Physical Validation** | `papers/Parallel Gradient Computation and Synchronization.pdf` | $16\times$ RTX 4090 GPUs on Llama-3.2-1B: reduces time from 72.25 min (Ring) to 32.93 min ($2.19\times$ speedup, $1.39\times$ over PS). |
| **PGCS 10T Simulation** | Section 3.1 in `paper.tex`, Table V | Cuts training time from 3,213 days (PS) and 1,049 days (Ring) down to 435 days (86.46% speedup over PS). |
| **Mist 4-Stream Scheduling** | Section 3.2 in `paper.tex`, `notes/mine/mist_notes.md` | Concurrent streams: Compute, NCCL, D2H, H2D; per-layer optimizer updates before forward pass. |
| **Mist Symbolic Profiling** | Section 3.2 in `paper.tex` | PyTorch meta-devices + fake tensors: **1.79% runtime error**, **2.10% peak memory error**, $>10^5\times$ evaluation speedup. |
| **Mist Speedup Benchmarks** | Table VI in `paper.tex` | FlashAttention enabled across 32 L4 (PCIe Gen3) / A100 (NVLink): GPT-3 ($1.22\times$/$1.20\times$), LLaMA-2 ($1.42\times$/$1.48\times$), Falcon ($1.30\times$/$1.40\times$). |
| **ZeRO-3 1.5x Penalty Derivation** | Section 4.3 in `paper.tex`, `notes/` | $\Phi_{\text{DP}} \approx 2|W|$ vs. $\Phi_{\text{ZeRO-3}} \approx 3|W| \implies \frac{\Phi_{\text{ZeRO-3}}}{\Phi_{\text{DP}}} = \frac{3|W|}{2|W|} = 1.5\times$. |
| **Evaluation Framework** | Table VII in `paper.tex` | 6 vectors: Throughput, MFU, Scaling Efficiency, Tail Latency Ratio ($p_{99.9}/p_{50}$), Failure Recovery Overhead, Time-to-Target-Loss. |
