# Quantization and tensor placement for Qwen4-35B-A3B (abliterated) on the Radeon 890M (Vulkan)

Researched 2026-12-19. "Local" citations are read-only checks on balaur: GGUF headers parsed with a small pure-Python reader (header only, no model load), `ls`/`fincore`/`/proc`, `journalctl --user -u llama-server`, and the llama.cpp b13418 source in `~/.local/src/llama.cpp`. For other quants, only the GGUF header (first 25 MB, via an HTTP range request) was fetched. No model was downloaded or loaded.

## Q0. What Qwen4-35B-A3B is (architecture as it affects bandwidth)

### Takeaway
Qwen4-35B-A3B is a hybrid MoE: 40 layers plus 1 MTP layer, 256 experts with 8 routed + 1 shared, and small experts (512 wide). It also has unusually heavy *dense* per-token weights (Gated DeltaNet/sparse-attention projections, 4-branch "hyper-connection" matrices, a 248K-vocab output head) and a separate 20.5B-value n-gram "engram" lookup table. In every published quant the dense part, not the experts, is most of the bytes read per token.

### Cited Findings
- Model card: 35B total, 3B active, "plus 20B n-gram embedding and 2B MTP". Hidden 2048, 40 layers laid out as 10 × (3 × Gated DeltaNet→MoE + 1 × Qwen Sparse Attention→MoE). 256 experts, 8 routed + 1 shared, expert intermediate 512. Gated residual with 4 branches and rank 256. N-gram embedding of 10M entries (bigrams/trigrams at layer 2). 1 MTP layer. 1,048,576 native context. Released Dec 4, 2026 — [unsloth/Qwen4-35B-A3B-GGUF README](https://huggingface.co/unsloth/Qwen4-35B-A3B-GGUF); [Unsloth Qwen4 docs](https://unsloth.ai/docs/models/qwen4)
- The engram is `per_layer_token_embd.weight`, 128 × 160,003,584 = 20.5B values, stored in the second GGUF file of every quant — [Unsloth engram README](https://huggingface.co/unsloth/Qwen4-35B-A3B-GGUF/blob/main/engram/README.md)
- Local GGUF header of the running file: arch `qwen4exp`, `block_count=41` (40 + MTP), `expert_count=256`, `expert_used_count=8`, `hyper_connection.count=4`, `ple.layers=[1]`, `ple.ngram_size=3`, `ple.heads_per_ngram=8`, `embedding_length_per_layer_input=128`, `nextn_predict_layers=1`, imatrix `imatrix_unsloth.gguf` — local: header of `~/.local/share/models/Qwen4-35B-A3B-abliterated/Qwen4-35B-A3B-UD-Q6_K_XL-00001-of-00002.gguf`
- Local tensor sizes, UD-Q6_K_XL shard 1. Routed experts: 3 × 8672 MiB (Q6_K, MTP layer Q8_0). Dense tensors are all **Q8_0**: `attn_qkv_gate` 765 MiB (30 DeltaNet layers); `output.weight` 515 MiB; `ssm_out` 255 MiB; `attn_q` 187 MiB; `attn_output` 94 MiB; four `hc_*` hyper-connection tensors ~350 MiB in total; shared experts 131 MiB. The router `ffn_gate_inp` is F32, 82 MiB. Shard 2 is a single tensor, `per_layer_token_embd.weight`, Q8_0, 20,752 MiB — local GGUF header
- llama.cpp support landed in PR #33626, merged Dec 3, 2026. The PR page holds almost no technical detail — [llama.cpp #33626](https://github.com/ggml-org/llama.cpp/pull/33626)

### Inferences
- Per-token MTP draft cost: the MTP layer's active weights are ~0.086 GB in UD-Q6_K_XL. Each draft step presumably also reads the shared 0.54 GB Q8_0 output head (no separate head tensor exists in the GGUF). So at `--spec-draft-n-max 2`, drafting may add up to ~1.25 GB of reads per cycle, against 3.39 GB for verification. This is not verified in the source.

### Gaps
- No official Qwen4 technical report was read. The qwen.ai blog URL is referenced but was not fetched.

## Q1. Which quants of this exact model are published, and their sizes

### Takeaway
huihui-ai's repo mirrors **every Unsloth UD quant, abliterated**, from UD-IQ1_S up to UD-Q8_K_XL plus BF16. It also has four abliterated ISTA-DASLab GSQ-RCO IQ builds and a patch kit. No MXFP4 file exists for this model in either repo. Shard 2 (the engram) is byte-identical to Unsloth's, and only three engram precisions exist: Q8_0 for Q6+, Q5_1 for Q5, IQ4_NL for Q4 and below.

### Cited Findings
- huihui-ai/Huihui-Qwen4-35B-A3B-abliterated-GGUF, `unsloth/` folder, shard 1 + shard 2 (GB = 10^9), from the HF API file listing — [HF API tree](https://huggingface.co/api/models/huihui-ai/Huihui-Qwen4-35B-A3B-abliterated-GGUF/tree/main?recursive=true):
  - UD-Q8_K_XL 40.53 + 21.76
  - **UD-Q6_K_XL 30.45 + 21.76 (current)**
  - UD-Q6_K 29.19 + 21.76
  - UD-Q5_K_XL 27.84 + 15.36
  - UD-Q5_K_M 27.02 + 15.36
  - UD-Q5_K_S 25.90 + 15.36
  - UD-Q4_K_XL 24.72 + 11.52
  - UD-Q4_K_M 23.66 + 11.52
  - UD-Q4_K_S 22.66 + 11.52
  - UD-IQ4_NL 21.58 + 11.52
  - UD-IQ4_XS 20.52 + 11.52
  - UD-Q3_K_XL 19.36 + 11.52
  - UD-IQ3_S 18.29
  - UD-IQ3_XXS 17.21
  - UD-Q2_K_XL 16.16
  - UD-IQ2_M 15.09
  - UD-IQ2_S 14.02
  - UD-IQ2_XS 12.95
  - UD-IQ2_XXS 11.88
  - UD-IQ1_M 10.83
  - UD-IQ1_S 9.75
  - Q8_0 38.23 + 21.76
  - BF16 in 3 parts
  - mmproj-BF16 0.90
- The same repo has `ISTA-DASLab/` abliterated shard-1 files: GSQ-RCO IQ2_S 13.39, Q2_K_XL 14.46, IQ3_XXS 15.54, IQ3_S 16.61 GB. They use a separate n-gram file. A `ukisai-Swift/` copy of these comes with a 40.96 GB BF16 n-gram table — same listing.
- Shard 1 of the huihui UD files has a different sha256 from Unsloth's: Q6_K_XL is 4b6db01c… vs 106ea147…, so it is the abliterated version. Shard 2 is identical (537fac73… for Q8_0, 936673997… for Q5_1, 419b9385… for IQ4_NL) — [huihui tree API](https://huggingface.co/api/models/huihui-ai/Huihui-Qwen4-35B-A3B-abliterated-GGUF/tree/main?recursive=true); [unsloth tree API](https://huggingface.co/api/models/unsloth/Qwen4-35B-A3B-GGUF/tree/main?recursive=true)
- huihui: "Only ablated layers 3–31 (0-indexed)". The `patch-unsloth` kit can patch any Unsloth quant from UD-IQ1_S to BF16, as well as the ISTA-DASLab and ukisai-Swift GSQ-RCO builds — [huihui README](https://huggingface.co/huihui-ai/Huihui-Qwen4-35B-A3B-abliterated-GGUF)
- Repo commits run from Dec 9 to Dec 13, 2026 (several "Upload folder" commits). The local files are dated Dec 17 — [HF commits API](https://huggingface.co/api/models/huihui-ai/Huihui-Qwen4-35B-A3B-abliterated-GGUF/commits/main); local `ls -l`
- Engram tables: Q8_0 21.76 GB (in UD-Q6_K/Q6_K_XL/Q8_K_XL), Q5_1 15.36 GB (UD-Q5_*), IQ4_NL 11.52 GB (UD-IQ1_S through UD-Q4_K_XL). "K-quants … need rows that are a multiple of 256, so this table cannot be stored as Q5_K or Q6_K." llama.cpp's `--ple` loads a different table file, so a quant can be paired with any table — [Unsloth engram README](https://huggingface.co/unsloth/Qwen4-35B-A3B-GGUF/blob/main/engram/README.md)
- `--ple` is an alias for `--shard` in b13418 ("paths may live anywhere") — local: `~/.local/src/llama.cpp/common/arg.cpp:3082`
- ISTA-DASLab GSQ-RCO (non-abliterated) has more files: Q3_K_XXS 14.46, Q3_K 16.61, Q3_K_XL 18.77 and Q4_K_S 20.92 GB, with the n-gram table at BF16 40.96 or Q8_0 21.76. ISTA keeps `token_embd` at BF16 — [ISTA-DASLab repo](https://huggingface.co/ISTA-DASLab/Qwen4-35B-A3B-GSQ-RCO-GGUF)
- Unsloth publishes standalone MTP heads at Q4_K/Q5_K/Q6_K/Q8_0/BF16. The MTP layer was updated Dec 7: on a B200, mean accepted length went from 2.51 to 3.07 at 3 draft tokens, and the built-in head's speedup from 1.31x to 1.51x. `graft_mtp.py` updates old files in place — [Unsloth MTP README](https://huggingface.co/unsloth/Qwen4-35B-A3B-GGUF/blob/main/MTP/README.md)
- No MXFP4 file appears in the huihui, Unsloth or ISTA listings — the listings above.

### Inferences
- The per-tensor layouts of the alternatives (from their headers) show how little most of them change:
  - UD-Q5_K_XL: experts Q5_K/Q6_K; dense still Q8_0 except `token_embd` at Q6_K.
  - UD-Q4_K_XL: experts Q4_K/Q5_K/Q6_K; output head Q6_K; `token_embd` IQ4_NL; rest Q8_0.
  - UD-Q4_K_M: experts IQ4_XS/Q4_K/Q5_K/Q6_K; output head Q8_0.
  - UD-IQ4_XS: experts IQ4_XS (gate/up) and Q4_K (down); **`attn_qkv_gate` Q5_K and `hc_*_up` Q6_K** (the only one that also trims dense tensors); output head Q6_K.
  - ISTA Q4_K_S: experts mostly IQ4_XS/Q4_K; dense Q8_0; output head Q6_K.
  - Local: headers of `unsloth/UD-*/…-00001-of-00002.gguf` and the ISTA Q4_K_S/Q3_K files.
- Since shard 2 here is byte-identical to Unsloth's Q8_0 table, a switch to another UD quant only needs that quant's shard 1. Pass `--ple <existing shard 2>` to keep the better Q8_0 table and skip the 11.5–15.4 GB table download.
- The local MTP layer is Q8_0. It was not checked whether huihui's Dec 10–13 uploads carry the updated (Dec 7) MTP layer. The uploads postdate the update, so they probably do, but this is unverified.

### Gaps
- No direct sha comparison was made between huihui's MTP bytes and Unsloth's current ones.
- The type id 42 in ISTA Q3_K/IQ3_S headers is unknown to my parser, so their exact bytes/token are approximate.

## Q2. Vulkan kernel speed per quant type on RDNA3/RDNA3.5

### Takeaway
On 2026 Vulkan builds, IQ4_XS/IQ4_NL are **not** slow on RDNA3.5. Decode for 4-bit types is within ~5–8% of each other per file size. Legacy Q4_0 is fastest and IQ4_XS edges Q4_K_S. The "IQ quants are slow on Vulkan" folklore is out of date for IQ4, and now also for prefill on IQ1/IQ2. Qwen4 decode on iGPUs is partly **dispatch/compute-bound** (many small hyper-connection mat-vecs). Fewer weight bytes therefore buy less than linear speed.

### Cited Findings
- Strix Halo (8060S, Vulkan RADV), Qwen3.6-35B-A3B, build b9049 (May 2026), tg128:
  - Q4_0 81.30
  - IQ4_NL 77.29
  - Q4_K_M 76.94
  - UD-Q4_K_M 62.56
  - pp512: 1243 / 1199 / 1106 / 1059 in the same order

  The UD file's slower decode matches its larger high-precision share — [hogeheer strix-halo-guide BENCHMARKS](https://github.com/hogeheer499-commits/strix-halo-guide/blob/main/BENCHMARKS.md)
- Same guide, Qwen3-30B-A3B-Instruct-2507 at b9467 (June 2026): IQ4_XS tg128 100.58 vs Q4_K_S 94.37, and pp512 1418 vs 1273 — [hogeheer BENCHMARKS](https://github.com/hogeheer499-commits/strix-halo-guide/blob/main/BENCHMARKS.md)
- b13391 (Dec 2026): Vulkan builds the integer-dot `mul_mmq` for the legacy and K quants plus iq3_s, iq4_nl and iq4_xs. It now adds IQ1/IQ2 paths, which "previously … fall back to the LUT decode with fp16 math". Qwen4-35B-A3B IQ2_S on an Arc A770M went from pp512 444 to 619 tok/s, "with decode unchanged" — [b13391 release notes](https://newreleases.io/project/github/ggml-org/llama.cpp/release/b13391)
- Radeon 890M (HX 370, RADV, GTT 48 GiB), Qwen3.5-35B-A3B UD-Q4_K_M (18.48 GiB): tg128 fell from 24.80 (b10830) to 20.32 (b12387). The issue was resolved by b12977, which reached **tg128 29.53, pp512 516.23** (provenance and drivers also changed; not a clean A/B) — [llama.cpp #32290](https://github.com/ggml-org/llama.cpp/issues/32290)
- Qwen4 on Intel Iris Xe (Vulkan, b13004/b13065): decode keeps the GPU ~98% busy. The decode graph has 3204 nodes for Qwen4 vs 2419 for Qwen3.6. Per-token GPU time is 39.1 ms for routed experts, 41.6 ms for dense mat-muls, 13.8 ms for hyper-connection mat-muls, 11.1 ms for the output head and 5.2 ms for ~800 glue dispatches. The small `hc_*` mat-vecs "run far below the throughput of the large ones". A second reporter measured the q8_0 8192×256 mat-vec at ~19 GB/s vs ~38 GB/s for the largest q8_0 mat-vec — [llama.cpp #34069](https://github.com/ggml-org/llama.cpp/issues/34069)
- On an Arc B390 iGPU with a fork carrying Qwen4-specific Vulkan kernels (ISTA IQ3_XXS, Q8 PLE on CPU/mmap): tg128 33.59 without speculation. With MTP: n-max 2 gave 49.3 and n-max 3 gave 52.4 tok/s. The fork has `LLAMA_MTP_HEAD_QUANT`/`LLAMA_MTP_HEAD_ROWS` env vars — [llama.cpp #34069 comment](https://github.com/ggml-org/llama.cpp/issues/34069)
- On the Unsloth B200 table, decode is ~flat across quants (152–172 tok/s), so it is not bandwidth-bound there and is not predictive for an iGPU — [Unsloth Qwen4 docs](https://unsloth.ai/docs/models/qwen4)
- Owner's earlier local measurement: UD-Q6_K_XL decode was ~25–30% faster than Q8 — local: comment in `/home/alex/Projects/balaur/bin/llama-setup`

### Inferences
- The Q8→Q6 gain the owner measured (~25–30%) is at least as large as the byte reduction would predict. Q8_0 shard 1 is 38.2 vs 30.45 GB, and active bytes fall less than that because dense stays Q8_0. So Q6_K mat-vecs are not a bottleneck on this GPU.
- Nothing suggests IQ4_XS or Q4_K would be slower per byte than Q6_K on RADV for decode. For prefill, all candidate types use the int-dot mmq path.
- `LLAMA_MTP_HEAD_*` (quantize or truncate the MTP draft head) is not in mainline b13418: grep found nothing in `~/.local/src/llama.cpp`.

### Gaps
- I found no published per-quant tg/pp table for Qwen4-35B-A3B on the Radeon 890M or any RDNA3.5 iGPU. There is also no Q6_K vs Q4_K vs IQ4_XS comparison for a MoE on Vulkan. The Strix Halo numbers are for Qwen3/3.6, from mid-2026 builds.
- No MXFP4 vs K-quant decode comparison was found for Vulkan on RDNA3.5. gpt-oss MXFP4 rows exist but use a different model.

## Q3. Quality cost: KLD / accuracy per quant

### Takeaway
Unsloth's Qwen4-35B-A3B data shows mean KLD vs BF16 of:
- 0.0247 for UD-Q6_K_XL
- 0.0278 for UD-Q5_K_XL
- 0.0375 for UD-Q4_K_XL
- 0.0532 for UD-IQ4_XS

Benchmark accuracy is flat across all of them (94.9–95.2% vs BF16 95.3%). Crucially, Qwen4 shows ~0.03 mean KLD between *any two backends or builds* at the same quant. Q6→Q5 (Δ0.003) is therefore far inside that noise floor, and even Q6→Q4_K_XL (Δ0.013) is below it.

### Cited Findings
- Unsloth Qwen4-35B-A3B (mean KLD / top-1 agreement / 4-benchmark accuracy):
  - UD-Q8_K_XL 0.0171 / 95.49% / 94.8%
  - **UD-Q6_K_XL 0.0247 / 94.52% / 94.9%**
  - UD-Q6_K 0.0259 / 94.35% / 95.3%
  - UD-Q5_K_XL 0.0278 / 94.20% / 95.0%
  - UD-Q5_K_M 0.0292 / 94.00% / 95.2%
  - UD-Q5_K_S 0.0319 / 93.78% / 95.3%
  - UD-Q4_K_XL 0.0375 / 93.20% / 95.0%
  - UD-Q4_K_M 0.0387 / 93.20% / 94.4%
  - UD-Q4_K_S 0.0429 / 92.72% / 94.5%
  - UD-IQ4_NL 0.0474 / 92.34% / 95.0%
  - UD-IQ4_XS 0.0532 / 91.83% / 95.2%
  - UD-Q3_K_XL 0.0569 / 91.39% / 94.0%
  - BF16 accuracy 95.3%

  Source: [Unsloth Qwen4 docs](https://unsloth.ai/docs/models/qwen4)
- PPL vs BF16: UD-Q4_K_XL +3.49%, UD-Q4_K_M +3.59%, UD-Q4_K_S +3.56%, UD-IQ4_NL +3.83%. No PPL is given for Q5/Q6 — [Unsloth Qwen4 docs](https://unsloth.ai/docs/models/qwen4)
- Engram precision effect (mean KLD with UD-Q4_K_XL): BF16 table 0.0352, Q8_0 0.0352, Q5_1 0.0358, IQ4_NL 0.0375. "A Q8_0 table reduced mean KLD by about 6%"; BF16 adds nothing over Q8_0 — [Unsloth Qwen4 docs](https://unsloth.ai/docs/models/qwen4)
- Tool calling (BFCL v3 vs UD-Q8_K_XL): only UD-IQ1_S drops significantly. Other quants range from −3.0 to +0.2 points. Long context (RULER 32K–128K): UD-Q4_K_XL, UD-IQ4_XS and UD-Q8_K_XL all score 1.000. On vision, UD-Q4_K_XL/Q5/Q6 all fall within ±1.5 points — [Unsloth Qwen4 docs](https://unsloth.ai/docs/models/qwen4)
- Backend noise: same UD-Q6_K_XL GGUF, mean KLD 0.0325 for CPU vs Vulkan (b13209), 0.0334 for CPU vs ROCm, and 0.0316 for **CPU b13004 vs CPU b13209**. The Qwen3.6 control showed 0.0080. Same-top-p was ~92% for Qwen4 vs 95.6% for Qwen3.6. The reporter concludes Qwen4 is "about 4x more sensitive to small numerical differences". The issue is still open — [llama.cpp #34491](https://github.com/ggml-org/llama.cpp/issues/34491)
- ISTA-DASLab GSQ-RCO K builds, reasoning effort xhigh, 4-benchmark recovery vs BF16: Q4_K_S 100.6%, Q3_K 99.8%, Q3_K_XL 99.6%, Q3_K_XXS 96.9%. IQ builds (5 benchmarks): IQ3_XXS 100.2%, IQ3_S 98.4%, Q2_K_XL 96.0%, IQ2_S 95.3%. "Differences … within the noise" — [ISTA-DASLab model card](https://huggingface.co/ISTA-DASLab/Qwen4-35B-A3B-GSQ-RCO-GGUF)

### Inferences
- "Near-lossless" holds for UD-Q5_K_XL as much as for UD-Q6_K_XL: the KLD difference is ~1/10 of the build-to-build noise. UD-Q4_K_XL (KLD +0.013, top-1 −1.3 pts) is still below that noise floor and shows no benchmark loss. UD-IQ4_XS is the first step with a clearly larger KLD (2.2× Q6_K_XL), though Unsloth's accuracy did not move.
- All of this KLD data is for the base model. Abliteration (layers 3–31) changes the weights, but the quantization error should be similar.

### Gaps
- No KLD data exists for the abliterated quants specifically.
- No 99th-percentile KLD was found for Q5/Q6. It is given only for the 4-bit GGUFs: UD-Q4_K_XL 0.543, UD-Q4_K_M 0.574.

## Q4. Expected decode speed: bytes per token per quant

### Takeaway
UD-Q6_K_XL reads ~3.39 GB of weights per generated token, of which only **0.83 GB are routed experts**. The other 2.56 GB are dense Q8_0 tensors (attention/DeltaNet, hyper-connections, shared experts, output head) that most lower quants leave unchanged. Ideal bandwidth-bound gains are therefore:
- Q5_K_XL: ~+2%
- Q4_K_M: ~+6%
- Q4_K_XL: ~+9%
- ISTA Q4_K_S: ~+13%
- **UD-IQ4_XS: ~+27%**, the only one that also trims dense tensors

Real gains will be smaller, because Qwen4 decode is partly dispatch-bound.

### Cited Findings
- Bytes read per main-model token: 40 layers; 8/256 of the routed expert tensors plus all non-expert tensors, including `output.weight`; excluding lookups and the MTP layer. Computed from the GGUF headers (local):

  | Quant | Shard 1 | Experts/token | Dense/token | **Total/token** | MTP layer/draft (excl. output head) |
  |---|---|---|---|---|---|
  | UD-Q6_K_XL (current) | 30.44 GB | 0.826 | 2.560 | **3.386 GB** | 0.086 |
  | UD-Q5_K_XL | 27.83 | 0.754 | 2.560 | **3.315** (−2.1%) | 0.068 |
  | UD-Q4_K_M | 23.65 | 0.630 | 2.560 | **3.190** (−5.8%) | 0.058 |
  | UD-Q4_K_XL | 24.71 | 0.668 | 2.437 | **3.106** (−8.3%) | 0.058 |
  | ISTA GSQ-RCO Q4_K_S (not abliterated as published) | 20.91 | 0.530 | 2.464 | **2.994** (−11.6%) | 0.048 |
  | UD-IQ4_XS | 20.51 | 0.545 | 2.113 | **2.659** (−21.5%) | 0.058 |
- Radeon 890M on LPDDR5X-7500: Chips and Cheese measured **96.11 GB/s** Vulkan bandwidth vs 120 GB/s theoretical (Aug 2024 article, older data) — [Chips and Cheese](https://old.chipsandcheese.com/2024/08/24/amds-radeon-890m-strix-points-bigger-igpu/)
- Measured decode today: 22.2 tok/s without MTP and 25.6 with MTP (service comment). Journal lines this morning show 23–30 tok/s per request with MTP — local: `/home/alex/Projects/balaur/systemd/llama-server.service`; `journalctl --user -u llama-server`
- Qwen4 decode on Vulkan iGPUs spends significant time in small hyper-connection mat-vecs (run at ~half the bandwidth of large ones) and ~800 elementwise dispatches per token — [llama.cpp #34069](https://github.com/ggml-org/llama.cpp/issues/34069)

### Inferences
- 3.386 GB × 22.2 tok/s ≈ 75 GB/s effective, ~78% of the 96 GB/s measured peak, so decode is mostly bandwidth-bound. The ceiling at 96 GB/s would be ~28 tok/s for Q6_K_XL.
- Ideal no-MTP decode (bytes scaling from 22.2 tok/s): Q5_K_XL ~22.7, Q4_K_M ~23.6, Q4_K_XL ~24.2, ISTA Q4_K_S ~25.1, UD-IQ4_XS ~28.3 tok/s. Fixed per-token overhead (dispatch, glue ops, sampling) does not shrink with bytes, so expect perhaps 60–80% of these gains. These are estimates and unmeasured.
- MTP drafting probably reads the 0.54 GB Q8_0 output head once per draft token. Quants whose output head is Q6_K (UD-Q4_K_XL, UD-IQ4_XS, ISTA) also make drafts ~20% cheaper. This is unverified.
- The biggest untapped lever is the dense Q8_0 block (~2.4 GB/token). A custom requant with `llama-quantize --allow-requantize --tensor-type` could put `attn_qkv_gate`, `hc_*`, `ssm_out`, `attn_q/output`, shared experts and `output` at Q6_K while keeping the experts as they are. That would save ~0.5 GB/token (~15–19% faster in the ideal case). UD-IQ4_XS already puts `attn_qkv_gate` at Q5_K, so Unsloth considers these tensors tolerant. This is unbenchmarked and unmeasured for quality. Requantizing Q8_0→Q6_K stacks two rounding errors, and `llama-quantize` is not built by `llama-setup` today.
- Prefill (~260–460 tok/s in the journal) is compute-bound. The 4-bit int-dot paths are not slower than Q6_K. Strix Halo shows IQ4_XS/Q4_0 ahead of K-quants in pp512, so a 4-bit quant should not hurt prompt processing and may help slightly.

### Gaps
- No 890M measurement of Qwen4 at any quant other than the local Q6_K_XL.
- No bandwidth measurement on this exact machine: `pp_dpm_mclk` reports 1000 MHz, and the exact LPDDR5X speed was not confirmed.
- MTP acceptance per quant is reported as unchanged across quant sizes, but only on a B200 — [Unsloth MTP README](https://huggingface.co/unsloth/Qwen4-35B-A3B-GGUF/blob/main/MTP/README.md)

## Q5. Tensor placement: engram, embeddings/output, mmproj

### Takeaway
Keeping the engram on the CPU (lazy, mmapped) is correct and costs almost nothing: it is a 16-row lookup per token, ~2 KB. Live I/O is ~0.7 MB/s with negligible major faults. Moving it to the GPU would only burn ~21 GB of GTT. `token_embd` is a CPU lookup as well. `output.weight` is a large per-token GPU mat-vec, and its *precision* (Q8_0 vs Q6_K) matters more than its placement. The BF16 mmproj costs ~0.9 GB of memory but no decode bandwidth; `--no-mmproj-offload` frees GTT, not speed.

### Cited Findings
- "llama.cpp assigns both [token embedding and n-gram table] to the CPU as input layers, whatever `-ngl` is set to … neither is ever the operand of a matrix product, so their type has no effect on speed" — [ISTA-DASLab model card](https://huggingface.co/ISTA-DASLab/Qwen4-35B-A3B-GSQ-RCO-GGUF)
- `-ot per_layer_token_embd=CPU` keeps the table in system RAM. `--load-mode mmap --lazy-mode on` reads it from SSD on demand. Unsloth recommends both always — [Unsloth Qwen4 docs](https://unsloth.ai/docs/models/qwen4); [Unsloth engram README](https://huggingface.co/unsloth/Qwen4-35B-A3B-GGUF/blob/main/engram/README.md)
- b13418 `--lazy-mode`: "on: read the rows of such tensors from disk on demand instead of keeping them resident (requires mmap)"; "auto: on, but only for tensors larger than 4 GiB"; "off: always keep them resident" — local: `~/.local/src/llama.cpp/common/arg.cpp:2727`
- On Iris Xe, "only the token and per-layer embedding lookups run on the CPU" (2 backend splits) — [llama.cpp #34069](https://github.com/ggml-org/llama.cpp/issues/34069)
- Live process (PID 1281, 2h11m uptime) had 330 major faults in total, unchanged over a 60 s window. `read_bytes` grew 41 MB in 60 s while ~30 timing events were logged, i.e. ~0.7 MB/s. `fincore`: engram shard 4.9 of 20.3 GiB resident in the page cache, mmproj 861 MiB resident, shard 1 4.4 GiB. `free -g`: 13 GiB available. GTT used 33.7 GB of 49.4 GB; VRAM carve-out 8.56 of 8.59 GB used — local: `ps`, `/proc/PID/io`, `fincore`, `/sys/class/drm/card*/device/mem_info_*`
- Open issues: a feature request for an LRU RAM cache for PLE rows, because hot rows can be evicted from the page cache under memory pressure — [llama.cpp #34315](https://github.com/ggml-org/llama.cpp/issues/34315). `-ot per_layer_token_embd=CPU` is ignored when `fit=on` — [#33908](https://github.com/ggml-org/llama.cpp/issues/33908). fit-params ignores the PLE on UMA with `--lazy-mode off` — [#33662](https://github.com/ggml-org/llama.cpp/issues/33662).
- Unsloth: dropping UD-Q8_K_XL's table to IQ4_NL raised mean KLD by 33%; a Q8_0 table beats IQ4_NL by ~6% KLD on Q4_K_XL — [Unsloth Qwen4 docs](https://unsloth.ai/docs/models/qwen4)
- b13418 has `--mmproj-offload/--no-mmproj-offload` (default enabled) and `-mmdev/--mmproj-device` (none = don't offload) — local: `llama-server --help`; `common/arg.cpp:2618`
- Output head in the running file: `output.weight` [2048 × 248320] Q8_0, 515 MiB, i.e. ~16% of the bytes read per token. UD-Q4_K_XL and UD-IQ4_XS store it at Q6_K (398 MiB) — local GGUF headers

### Inferences
- The engram is not a decode bottleneck. Moving it into GPU memory would gain nothing: it is a gather, so llama.cpp places it on the CPU, and on UMA it is the same DRAM anyway. Smaller tables (Q5_1/IQ4_NL) save disk and page cache but cost KLD. Keep the Q8_0 table even if shard 1 changes, via `--ple`.
- A possible cold-cache cost exists during long prompt processing after other memory pressure: rows are read from NVMe on page-cache misses. The low read rate observed suggests it is small. It was not measured under pp specifically.
- mmproj: on UMA, `--no-mmproj-offload` moves 0.9 GB from GTT to ordinary RAM (the same DRAM). It does not change text decode or prefill speed, and image encoding would run on the CPU, slower. `--no-mmproj` frees the memory only if images are never needed. Neither is a speed lever.
- `output.weight` stays best on the GPU: the CPU reads the same DRAM with less compute. Lowering it to Q6_K (as the UD-Q4 quants do) saves ~0.12 GB/token, ~3.5%, plus the same on each MTP draft if the head is shared.

### Gaps
- No measurement of engram I/O during long prompt processing alone.
- No llama.cpp documentation was found on whether the MTP draft reuses `output.weight` per draft token.
- Placing `hc_*` or the router (F32, 82 MiB/token) differently was not investigated. A smaller router type is not an option in published files.
