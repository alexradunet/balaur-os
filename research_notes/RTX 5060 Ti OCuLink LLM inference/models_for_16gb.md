# Models and quants for an RTX 5060 Ti 16 GB (+~64 GB RAM): fit-in-VRAM vs MoE with expert offload (as of 2026-12-19)

Context: the current model is huihui-ai abliterated Qwen4-35B-A3B, Unsloth UD-Q6_K_XL (~30.5 GB main + 21.8 GB engram table on CPU), MTP, mmproj, 256K context. Researched 2026-12-19. Many 2026 sources are secondary or community. Primary sources are marked where used: Qwen GitHub, HF config.json, Unsloth docs.

## 1. What exists that fits 16 GB, and which have abliterated versions

### Takeaway
Qwen4 has only **one open-weight model so far**, the 35B-A3B MoE (released 2026-12-04). There are no dense Qwen4 sizes. The realistic candidates that fit fully in 16 GB are:
- Qwen3.8-27B dense, at a 3-bit quant;
- Gemma 4 12B Unified dense, or Gemma 4 26B-A4B at low bits;
- gpt-oss-20b in MXFP4.

Qwen3.8-27B and Gemma 4 12B have abliterated/heretic GGUFs. A huihui-ai Qwen4 abliterated build exists on Ollama, but I could not find its HF card.

### Cited Findings
- **Qwen4 lineup.** The Qwen4 README says Qwen4-35B-A3B has been available since 2026-12-04 on the HF Hub and ModelScope. It names no dense sizes and no dates for other sizes. Qwen3.8-Flash-Next (2026-08-26) is an architecture preview: 125B main params + 51B N-gram embedding, 6B active. The "full Qwen4 family" will be built on it. — [QwenLM/Qwen4 README](https://raw.githubusercontent.com/QwenLM/Qwen4/main/README.md)
- **Status of the rest of the family.** Secondary reports from the September 2026 Apsara keynote mention a Max/Plus/Flash lineup and a 27B open model. Other outlets say none of this is confirmed in written releases. Treat the rest of the family as unconfirmed. — [tech-insider](https://tech-insider.org/qwen4-four-variants-no-confirmed-open-weights-alibaba-2026/), [pasqualepillitteri.it](https://pasqualepillitteri.it/en/news/42351/qwen4-models-compared-max-35b-27b-air-and-which)
- **Qwen4-35B-A3B architecture** (HF config.json):
  - 40 layers, hidden size 2048;
  - 30 linear-attention (Gated DeltaNet) layers + 10 full/sparse-attention layers (full_attention_interval 4);
  - 16 query heads, **2 KV heads, head_dim 256**;
  - 256 experts, 8 routed + 1 shared, moe_intermediate 512;
  - max_position_embeddings 1,048,576;
  - MTP with 1 layer;
  - per-layer embedding (PLE/"engram") at layer 2, ngram_size 3, 10M-entry base vocab;
  - 27-layer vision encoder.

  — [Qwen/Qwen4-35B-A3B config.json](https://huggingface.co/Qwen/Qwen4-35B-A3B/raw/main/config.json)
- **Engram and MTP.** Unsloth describes the engram as "a 20B n-gram embedding with 10M bigram/trigram entries at layer 2" that can be kept on SSD/CPU. The MTP module is ~2B and embedded in all GGUFs. llama.cpp needs mainline from PR #33626 onward. — [Unsloth Qwen4-35B-A3B docs](https://unsloth.ai/docs/models/qwen4-35b-a3b)
- **Qwen3.8-27B is dense** (vision + reasoning, 256K context). Unsloth puts its 4-bit quants at 16–19 GB and 3-bit at 12–14 GB. MTP needs 1–2 GB extra. — [Unsloth Qwen3.8 docs](https://unsloth.ai/docs/models/qwen3.8.md)
- **Qwen3.8-27B attention layout.** 64 layers, of which only 16 are full attention (48 linear). — [dev.to write-up](https://dev.to/purpledoubled/run-qwen-38-27b-locally-real-gguf-sizes-the-kv-cache-trick-and-the-template-trap-114j) (secondary)
- **Qwen3.8-27B abliterated.** huihui-ai publishes `Huihui-Qwen3.8-27B-abliterated-GGUF` (Q2_K, Q4_K, Q6_K_L, Q8_0_L mentioned) and Ollama `huihui_ai/Qwen3.8-abliterated`. — [HF huihui-ai GGUF](https://huggingface.co/huihui-ai/Huihui-Qwen3.8-27B-abliterated-GGUF), [huihui-ai models](https://huggingface.co/huihui-ai/models)
- **Qwen4 abliterated builds.**
  - huihui-ai: Ollama `huihui_ai/Qwen4-abliterated:35b-a3b-UD-IQ1_S` (~22 GB). No HF card was found by search. — [Ollama huihui_ai/Qwen4-abliterated](https://ollama.com/huihui_ai/Qwen4-abliterated)
  - Other abliterated Qwen4-35B-A3B builds: OBLITERATUS and w3joe. — [AlphaSignal](https://alphasignal.ai/model/obliteratus-strips-qwen4-35b-s-refusals-through-pure-weight-surgery), [OrcaRouter](https://www.orcarouter.ai/models/w3joe/qwen4-35b-a3b-abliterated)
- **Gemma 4 sizes.** E2B, E4B, 12B Unified (dense, 256K), 26B-A4B (MoE, 4B active, 256K) and 31B dense (256K).
  - 4-bit GGUF memory (RAM+VRAM): 12B 7–8 GB, 26B-A4B 16–18 GB, 31B 17–20 GB.
  - QAT and MTP variants were released June 2026.

  — [Unsloth Gemma 4 docs](https://unsloth.ai/docs/models/gemma-4.md)
- **Gemma 4 abliterated.** Abliterated/heretic Gemma 4 12B GGUFs exist (mradermacher, igorls heretic, DuoNeural, llmfan46), none from Unsloth. — [mradermacher](https://huggingface.co/mradermacher/gemma-4-12B-it-abliterated-uncensored-GGUF), [igorls heretic](https://huggingface.co/igorls/gemma-4-12B-it-heretic-GGUF)
- **gpt-oss-20b on the 5060 Ti.** It runs in MXFP4 at full 128K context, measured at 43.8 t/s token generation and 685 t/s prompt processing @128K (March 2026 testing). — [hardware-corner](https://www.hardware-corner.net/gpu-llm-benchmarks/rtx-5060-ti-16gb/). A conflicting claim of ~9 tok/s at 128K is unverified: [dev.to](https://dev.to/jovan_chan_9500711396d4e6/gpt-oss-20b-for-local-ai-in-2026-225-toks-on-rtx-4090-the-128k-context-trap-and-which-gpu-you-53ij)
- **Older 14B-class options** that fit easily: Qwen3 14B (strong tool-call F1 0.971 in Docker's eval) and Ministral 3 14B (~70 t/s on a 4080). — [Docker blog](https://www.docker.com/blog/local-llm-tool-calling-a-practical-evaluation/)

### Inferences
- Under "dense Qwen4 in VRAM", only previous-generation Qwen (3.8-27B) is on offer. A "Qwen4 27B open model" was mentioned at the keynote but has not shipped.
- GLM, Mistral and DeepSeek distills were not covered in depth: the call budget ran out. Gemma 4 12B and gpt-oss-20b are the main non-Qwen fits.

### Gaps
- No HF model card was found for huihui-ai's Qwen4-35B-A3B abliterated. The user already runs one, so it likely exists, but its quant list and abliteration method are unverified here.
- I found no abliterated gpt-oss-20b and did not check GLM, Mistral or DeepSeek 2026 small models.

## 2. Qwen4-35B-A3B on 16 GB: quant sizes, expert offload, quality loss vs Q6

### Takeaway
No Qwen4-35B-A3B quant fits in 16 GB by itself, but the design suits offload:
- Only ~2–3 GB of the "main" weights are not experts. With experts (and the engram) on CPU, the GPU holds attention, shared weights, KV, MTP and mmproj, and spare VRAM takes part of the experts.
- Unsloth's KLD numbers show UD-Q4_K_XL at mean KLD 0.0375 vs 0.0247 for UD-Q6_K_XL, with equal task accuracy (95.0% vs 94.9%).
- UD-IQ4_XS and UD-Q3_K_XL stay within ~1 point.

Dropping from Q6 to Q4 frees ~6 GB of RAM and RAM bandwidth for almost no measurable quality loss.

### Cited Findings
- **Unsloth GGUF download sizes** (these include the engram table):

  | Quant | Size |
  |---|---|
  | UD-IQ2_M | 26.6 GB |
  | UD-Q2_K_XL | 27.7 GB |
  | UD-IQ3_XXS | 28.7 GB |
  | UD-Q3_K_XL | 30.9 GB |
  | UD-IQ4_XS | 32.0 GB |
  | UD-IQ4_NL | 33.1 GB |
  | UD-Q4_K_M | 35.2 GB |
  | UD-Q4_K_XL | 36.2 GB |
  | UD-Q5_K_XL | 43.2 GB |
  | UD-Q6_K_XL | 52.2 GB |
  | UD-Q8_K_XL | 62.3 GB |

  — [Unsloth Qwen4 docs](https://unsloth.ai/docs/models/qwen4-35b-a3b)
- **UD-Q4_K_XL file split.** Two files: 24.7 GB + 11.5 GB. — [HF unsloth/Qwen4-35B-A3B-GGUF UD-Q4_K_XL](https://huggingface.co/unsloth/Qwen4-35B-A3B-GGUF/tree/main/UD-Q4_K_XL)
- **Engram table sizes and their KLD effect** (measured with UD-Q4_K_XL):

  | Table | Size | Mean KLD |
  |---|---|---|
  | BF16 | 40.96 GB | — |
  | Q8_0 | 21.76 GB | 0.0352 |
  | Q5_1 | 15.36 GB | 0.0358 |
  | IQ4_NL | 11.52 GB | 0.0375 |

  "The last GGUF file holds the engram." A Q8_0 table cuts mean KLD ~6% vs IQ4_NL. BF16 gives no gain over Q8_0. — [Unsloth Qwen4 docs](https://unsloth.ai/docs/models/qwen4-35b-a3b)
- **Unsloth quant accuracy** (GSM8K/MATH-500/CRUXEval-O/MMLU-Pro, BF16 = 95.3%):

  | Quant | Accuracy | Top-1 agreement | Mean KLD |
  |---|---|---|---|
  | UD-IQ1_S | 89.6% | — | 0.3008 |
  | UD-IQ2_XS | 93.8% | — | 0.1616 |
  | UD-Q3_K_XL | 94.0% | 91.39% | 0.0569 |
  | UD-IQ4_XS | 95.2% | 91.83% | 0.0532 |
  | UD-Q4_K_XL | 95.0% | 93.20% | 0.0375 |
  | UD-Q6_K_XL | 94.9% | 94.52% | 0.0247 |
  | UD-Q8_K_XL | 94.8% | 95.49% | 0.0171 |

  — [Unsloth Qwen4 docs](https://unsloth.ai/docs/models/qwen4-35b-a3b)
- **Tool calling and long context by quant:**
  - BFCL v3 AST tool calling: most quants within ±3 points of UD-Q8_K_XL (0.870). UD-IQ4_NL scored 0.885, and only UD-IQ1_S dropped significantly (−5.2).
  - RULER-style long context at 32K/64K/128K: UD-Q3_K_XL, UD-IQ4_XS and UD-Q4_K_XL all 1.000.

  — [Unsloth Qwen4 docs](https://unsloth.ai/docs/models/qwen4-35b-a3b)
- **MTP head size by quant:** Q8_0 0.92 GB in Q6 quants, Q5_K 0.59 GB in Q4/IQ4 quants, Q4_K 0.49 GB in ≤Q3 quants.
  - Recommended `--spec-type draft-mtp --spec-draft-n-max 2`.
  - Acceptance ~0.89 at depth 1, ~0.68 at depth 2.
  - ~1.28–1.30x speedup at depth 1.

  — [Unsloth Qwen4 docs](https://unsloth.ai/docs/models/qwen4-35b-a3b)
- **Unsloth's 16 GB guidance:**
  - For 16 GB GPUs (RTX 5080 example), Unsloth suggests 2- or 3-bit (UD-Q3_K_XL), with the engram via `--load-mode mmap --lazy-mode on -ot per_layer_token_embd=CPU`.
  - It cites `--moe-cache-mib` (a MoE GPU expert cache): decode at 16 GB VRAM 127 t/s with the cache vs 70 t/s without. The test hardware/RAM for that table is not stated.

  — [Unsloth Qwen4 docs](https://unsloth.ai/docs/models/qwen4-35b-a3b)
- **Expert offload on a 5060 Ti (previous generation, same 35B-A3B shape).**
  - Qwen3.5-35B-A3B: ~40–44 tok/s with 100K context.
  - Community `--n-cpu-moe` sweet spot ~20–21 for 128K context.
  - Other guides give 12–30 tok/s for Qwen3.6-35B-A3B.

  Numbers vary by quant, MTP and RAM. — [ai-radar.it](https://ai-radar.it/article/qwen-3-5-35b-moe-40-token-s-su-rtx-5060-ti-con-contesto-100k), [compute-market guide](https://www.compute-market.com/blog/run-large-moe-models-small-gpu-2026), [llmhardware.io](https://llmhardware.io/guides/rtx-5060-ti-llm-guide)

### Inferences
- **Main-weight sizes.** The 11.5 GB second file of UD-Q4_K_XL matches the IQ4_NL engram table (11.52 GB). So UD-Q4_K_XL main weights ≈ 24.7 GB, vs 30.5 GB for UD-Q6_K_XL. The user's 21.8 GB engram is the Q8_0 table. Lower quants likely use smaller tables, so their "main" size can't be derived from the total; check the file split per folder.
- **Expert share, from config.json arithmetic.** Routed expert params = 40 layers × 256 experts × 3 × 2048 × 512 ≈ **32.2B**, i.e. ~92% of the 35B. Non-expert weights (attention, GDN, shared expert, ~1B in/out embeddings) are only ~2–3B params, roughly 2–2.5 GB at Q6.
- **VRAM budget with all experts on CPU:**

  | Item | Size |
  |---|---|
  | Non-expert weights | ~2.5 GB |
  | MTP (Q6 quant) | 0.9 GB |
  | mmproj F16 | 0.9 GB |
  | KV for 256K at f16 (section 3) | ~5.4 GB |
  | Compute buffers | ~1–2 GB |
  | **Total** | **~11 GB** |

  That leaves ~4–5 GB for experts on the GPU: ~15–20% of Q6 experts, or ~20–25% of Q4 experts. With q8_0 KV and Q4, about a third of the experts could live on the GPU.
- **Decode speed estimate.**
  - Per token, the CPU reads ~8/256 of expert weights ≈ 1B params. At Q6 (~6.6 bpw) that is ~0.85 GB; at Q4_K_XL ~0.6 GB.
  - Dual-channel DDR5 (~70–90 GB/s) puts the theoretical decode ceiling near ~100 t/s at Q6 and ~140 t/s at Q4. Real numbers will be well below this, given the 40–70 t/s range reported for the same shape. Q4 should be roughly 20–35% faster than Q6 at decode.
  - These estimates are mine, not measured.
- **Prompt processing over OCuLink.** llama.cpp normally ships CPU-resident expert weights to the GPU for large prompt batches. On OCuLink (PCIe 4.0 x4, ~7–8 GB/s), that transfer could dominate prefill time when experts are on CPU. A smaller quant (Q4 vs Q6) cuts it proportionally. Measure with llama-bench at several `-ub` sizes. This behaviour should be verified by the PCIe/OCuLink researcher.

### Gaps
- Exact `--moe-cache-mib` semantics, and the hardware behind Unsloth's 16 GB "127 t/s" row.
- No measured Qwen4-35B-A3B tok/s on an RTX 5060 Ti specifically.
- No KLD for the huihui abliterated variant. Abliteration adds its own drift, unmeasured.

## 3. KV cache per token and how much context fits

### Takeaway
Both Qwen hybrid models have very small KV caches:
- **Qwen4-35B-A3B: ~20 KiB/token at f16** (10 attention layers × 2 KV heads × 256 dim). 256K context ≈ 5.4 GB f16, or ≈ 2.9 GB at q8_0.
- Qwen3.8-27B (16 full-attention layers) is somewhat larger.

Context is not the constraint on 16 GB; weights are.

### Cited Findings
- **Qwen4-35B-A3B attention config:** 10 full-attention layers (out of 40), num_key_value_heads 2, head_dim 256. The sparse-attention indexer has 1 KV head, dim 128, compress ratio 4. The linear layers have 32 value heads × 128 dims (fixed-size state, no growth with context). — [config.json](https://huggingface.co/Qwen/Qwen4-35B-A3B/raw/main/config.json)
- **Qwen3.8-27B measured fits:**
  - Only 16 of 64 layers keep KV. — [dev.to](https://dev.to/purpledoubled/run-qwen-38-27b-locally-real-gguf-sizes-the-kv-cache-trick-and-the-template-trap-114j)
  - A 12.58 GB IQ3-MIX GGUF fits **128K context with q8_0 K + q4_0 V at ~15.0 GB total**. The 14.10 GB IQ4-MIX reaches ~16.0 GB and does not fit. — [vmarcelo/Qwen3.8-27B-MIX_GGUF](https://huggingface.co/vmarcelo/Qwen3.8-27B-MIX_GGUF) (third-party measurement)
  - Community figures of ~2 GB @32K, 4 GB @64K and 8 GB @128K are unverified. — [dev.to](https://dev.to/purpledoubled/run-qwen-38-27b-locally-real-gguf-sizes-the-kv-cache-trick-and-the-template-trap-114j)
- **Qwen3.8-27B at 4-bit on 16 GB.** An HF discussion says neither Q4_K_M nor UD-Q4_K_XL fully fits in 16 GB with KV and buffers, and IQ4_XS is too tight for ~50K context. — [Qwen3.8-27B discussion](https://huggingface.co/Qwen/Qwen3.8-27B/discussions/36)

### Inferences
- **Qwen4-35B-A3B, my arithmetic from config.json:**
  - 10 × 2 heads × 256 × (K+V) × 2 bytes = 20,480 B/token.
  - 128K: 2.7 GB f16 / 1.4 GB q8_0. 256K: 5.4 GB f16 / 2.9 GB q8_0. 1M: ~21 GB f16, which won't fit on GPU.
  - Indexer cache ≈ 10 × 128/4 × 2 B ≈ 0.6 KB/token, negligible.
  - Gated DeltaNet recurrent state ≈ 30 × 32 × 128 × 128 × 4 B ≈ 63 MB per sequence, constant.
  - This assumes llama.cpp stores a plain full KV for the QSA layers. QSA saves compute, not memory.
- **Context headroom.** For Qwen4 with experts on CPU, 256K at f16 KV is affordable. q8_0 KV frees ~2.5 GB for more GPU-resident experts.
- **Qwen3.8-27B.** If its full-attention layers are also 2–4 KV heads × 256 dim, KV is ~32–64 KiB/token. At IQ3 it fits ~64–128K with quantized KV, as measured above.

### Gaps
- Qwen3.8-27B's exact KV head count and head_dim were not fetched from its config.
- Gemma 4 (sliding-window/global mix) KV sizes were not found.

## 4. Dense in VRAM vs 35B-A3B MoE with offload: quality for agentic/tool use

### Takeaway
By Qwen's own benchmarks, **Qwen4-35B-A3B clearly beats the dense Qwen3.8-27B on agentic and coding tasks**: Terminal Bench 4.1 21.2 vs 5.6, DeepSWE 61.8 vs 42.2. Its quant quality holds up at Q4. The only dense model that fits 16 GB comparably (Qwen3.8-27B at 3-bit) is both older and weaker on agentic work. A 12–14B dense model (Gemma 4 12B, Qwen3 14B) is faster and fully in VRAM, but a tier lower.

For a sysadmin agent, **keep the MoE with experts on CPU** and drop to UD-Q4_K_XL or UD-IQ4_XS.

### Cited Findings
- **Qwen's official table** (via Unsloth), Qwen4-35B-A3B vs Qwen3.8-27B vs Qwen3.8-Flash-Next:

  | Benchmark | Qwen4-35B-A3B | Qwen3.8-27B | Qwen3.8-Flash-Next |
  |---|---|---|---|
  | Terminal Bench 4.1 | 21.2 | 5.6 | 24.2 |
  | DeepSWE v1.1 | 61.8 | 42.2 | 58.7 |
  | NL2Repo | 51.7 | 42.3 | 48.1 |
  | APEX Agents | 59.0 | 47.5 | 61.0 |
  | AutomationBench-AA | 57.9 | 48.2 | 55.9 |
  | GPQA | 86.9 | 89.2 | 91.7 |

  — [Unsloth Qwen4 docs](https://unsloth.ai/docs/models/qwen4-35b-a3b)
- **Qwen3.8-27B on other benchmarks:** Terminal Bench 2.1 73.0, SWE-bench Pro 61.7, IFBench 79.5. These are a different benchmark version than the Qwen4 table, so they are not directly comparable. — [Unsloth Qwen3.8 docs](https://unsloth.ai/docs/models/qwen3.8.md)
- **Gemma 4 Tau2 (agentic tool use)** (12B fits 16 GB at 4–8 bit):

  | Model | Tau2 | MRCR v2 128K |
  |---|---|---|
  | 31B | 76.9% | 66.4% |
  | 12B Unified | 69.0% | 43.4% |
  | 26B-A4B | 68.2% | 44.1% |

  — [Unsloth Gemma 4 docs](https://unsloth.ai/docs/models/gemma-4.md)
- **Unsloth tool-calling result.** Qwen4-35B-A3B BFCL v3 AST stays ~0.87 down to ~3-bit. — [Unsloth Qwen4 docs](https://unsloth.ai/docs/models/qwen4-35b-a3b)
- **Speed of dense 27B on a 5060 Ti.** Qwen3.6-27B Q4 runs ~22–28 t/s; one report gives 40 t/s (likely with MTP). — [aiweekly](https://aiweekly.co/alerts/qwen36-27b-hits-40-toks-on-single-rtx-5060-ti-16gb), [llmhardware.io](https://llmhardware.io/guides/rtx-5060-ti-llm-guide)

### Inferences
- **Quality.** A dense model in VRAM wins on predictability (no PCIe/RAM dependence) and sometimes on prefill speed. On agentic quality the Qwen4 MoE is ahead, and a 3-bit 27B dense loses further quality to quantization.
- **Speed.** Expected decode for the MoE with offload on this card is ~30–70 t/s, plus ~1.3x from MTP. That is comparable to or faster than a 27B dense at ~25–40 t/s.
- **Where offload hurts.** The main downside of the MoE with offload is prompt processing over OCuLink x4 (see section 2). For an agent that re-reads long tool outputs, prefill speed matters. This should be measured.
- **No cross-family comparison.** No head-to-head benchmark of Qwen4-35B-A3B vs Gemma 4 12B / gpt-oss-20b on the same agentic suite was found.

### Gaps
- No independent (non-vendor) agentic benchmark comparing these models.
- No measured effect of abliteration on tool-calling accuracy for Qwen4.

## 5. Native FP4 (NVFP4/MXFP4) on Blackwell, and GGUF engine use

### Takeaway
llama.cpp has an NVFP4 GGUF type, with CUDA kernels since March–April 2026. A Blackwell-native (sm_120 FP4 tensor core) path is reported from build b8967 (2026-04-29), but its status is inconsistent across sources.

FP4 tensor cores mostly speed up **prefill** (+43–68% reported), not decode (~0%), and save only ~7% size vs Q4_K_M. There is **no Unsloth NVFP4 GGUF for Qwen4-35B-A3B**. Unsloth's NVFP4 checkpoints target vLLM/SGLang.

The win is not worth leaving Unsloth UD GGUFs for, except possibly for prefill-heavy workloads.

### Cited Findings
- **llama.cpp NVFP4 PRs:**
  - `GGML_TYPE_NVFP4` CUDA dp4a #20644 (merged Mar 26)
  - MMQ #21074 (Apr 1)
  - Vulkan #21455/#21539 (Apr 10/14)
  - Blackwell-native #21896 (closed) and repost #22196 (listed open)
  - Build b8967 (2026-04-29) described as the first to dispatch to FP4 tensor cores on sm_120; the article is internally inconsistent on this.

  — [InsiderLLM FP4 guide, updated 2026-11-24](https://insiderllm.com/guides/fp4-inference-llamacpp-nvfp4-mxfp4/)
- **RTX 5090 numbers, Qwen3.6-27B-NVFP4, b8966 → b8967:** pp512 3,295 → 5,547 t/s (+68%), tg128 73.7 → 73.6 (no change). These are unverified community numbers. — [InsiderLLM](https://insiderllm.com/guides/fp4-inference-llamacpp-nvfp4-mxfp4/)
- **Size and tooling caveats:**
  - NVFP4 is ~4.5 bpw vs ~4.8 for Q4_K_M, about 7% smaller.
  - Some FP4 conversions loop, break tool calling, or lose MTP (0% draft acceptance).
  - Quality vs Q4_K_M has not been benchmarked independently.

  — [InsiderLLM](https://insiderllm.com/guides/fp4-inference-llamacpp-nvfp4-mxfp4/)
- **Failure reports:**
  - An NVFP4 GGUF that never produced output in llama-server (June 2026). — [llama.cpp discussion #23627](https://github.com/ggml-org/llama.cpp/discussions/23627)
  - MXFP4 build failures on sm_120 (ptxas). — [llama.cpp issue #19662](https://github.com/ggml-org/llama.cpp/issues/19662)
- **Unsloth Qwen4 GGUF repo:** only UD-IQ*/UD-Q* folders, BF16, Q8_0, MTP and engram. No NVFP4 GGUF. Unsloth's page says Qwen4 is supported in "GGUF, MLX, and NVFP4". — [HF tree](https://huggingface.co/unsloth/Qwen4-35B-A3B-GGUF/tree/main), [Unsloth Qwen4 docs](https://unsloth.ai/docs/models/qwen4-35b-a3b)
- **Unsloth NVFP4 for Qwen3.8-27B:**
  - Requires Blackwell; served with vLLM ≥0.25 or SGLang 0.5.19 (lm_head FP8).
  - ~1.5x vs BF16 at batch 1 (133.7 vs 89.8 tok/s).
  - Mean KLD 0.016–0.058 depending on domain.

  — [Unsloth Qwen3.8 docs](https://unsloth.ai/docs/models/qwen3.8.md)
- **Gemma 4 NVFP4 VRAM:** 12B 11 GB, 26B-A4B 26 GB, 31B 32 GB. Only the 12B fits 16 GB in NVFP4. — [Unsloth Gemma 4 docs](https://unsloth.ai/docs/models/gemma-4.md)
- **gpt-oss-20b** ships natively in MXFP4 and runs in llama.cpp on 16 GB RTX cards. — [NVIDIA blog](https://blogs.nvidia.com/blog/rtx-ai-garage-openai-oss)

### Inferences
- **FP4 doesn't help this setup's bottleneck.** Single-user decode is memory-bandwidth bound, and with expert offload it is RAM-bandwidth bound, so FP4 tensor cores barely help decode. They help GPU-side prefill, but with experts on CPU most prefill cost is the PCIe transfer, which FP4 shrinks only ~7% vs Q4_K.
- **Unsloth NVFP4 serving.** Unsloth's NVFP4 checkpoints are for vLLM/SGLang. They would mean a different engine and would not fit 16 GB for the 35B MoE without offload, which vLLM handles poorly. This is an inference, not verified.

### Gaps
- Whether PR #22196 (Blackwell-native NVFP4 MMA) is merged in current llama.cpp master as of December 2026 was not verified.
- No NVFP4 or MXFP4 Qwen4-35B-A3B GGUF was found, and no abliterated FP4 variant.
