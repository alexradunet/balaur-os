# llama.cpp on an RTX 5060 Ti 16 GB over OCuLink (PCIe 4.0 x4), with a Radeon 890M iGPU and 64 GB LPDDR5X: CUDA, hybrid MoE offload, ik_llama.cpp

Researched 2026-12-19. Current setup for reference: llama.cpp Vulkan b13418, Qwen4-35B-A3B abliterated UD-Q6_K_XL (30.5 GB main shard on the 890M via GTT, plus a 21.8 GB engram table on CPU), MTP, 256K ctx, 4 slots. Measured about 25.6 tok/s decode and 340 tok/s prefill.
Source quality: many of the sources are 2026 community blogs (insiderllm.com, akitaonrails.com) and NVIDIA forum posts. Few are llama.cpp primary sources. Build numbers are given where the source states them.

## 1. CUDA vs Vulkan on Blackwell; FA, FP4 kernels, build flags

### Takeaway
On NVIDIA, CUDA and Vulkan now decode at about the same speed for Qwen 35B-A3B MoE models. CUDA still usually wins prompt processing (PP), by a little on Qwen MoE and by a lot (up to about 2x) on gpt-oss/MXFP4, and it leads at long context. Native FP4 (NVFP4/MXFP4) tensor-core MMQ for sm_120 exists only in CUDA, and it helps prefill, not decode. For a 5060 Ti, build CUDA.

### Cited Findings
- On NVIDIA GB10 (DGX Spark, Blackwell) in March 2026 builds, CUDA led pp512 on every model tested. tg was close except on Nemotron-3-Super (Vulkan 5.3 vs CUDA 16.1 t/s). gpt-oss-20b FA=1: CUDA pp512 4006 / tg 69.1 vs Vulkan 2070 / 56.8 — [NVIDIA forum: Vulkan as alternative backend](https://forums.developer.nvidia.com/t/vulkan-as-alternative-backend-for-llama-cpp/363516)
- Same thread, 2026-03-26, Qwen3.5-35B-A3B Q6_K, FA=1: CUDA pp2048 1835 / tg256 59.8 vs Vulkan 1915 / 59.9 at empty context. At d64000: CUDA 1350 / 42.9 vs Vulkan 1269 / 44.7. So on Qwen MoE, Vulkan matched or beat CUDA — [same](https://forums.developer.nvidia.com/t/vulkan-as-alternative-backend-for-llama-cpp/363516)
- Same thread, 2026-06-21, Ubuntu 26 / CUDA 13.3, Qwen3.6-35B-A3B Q4_K_XL llama-bench: CUDA 2355 pp / 68.6 tg vs Vulkan 2395 / 66.4. With MTP in the server at 256K context: CUDA PP 1400 / TG 45.7 vs Vulkan 1176 / 39.8. CUDA leads at long context — [same](https://forums.developer.nvidia.com/t/vulkan-as-alternative-backend-for-llama-cpp/363516)
- Vulkan on NVIDIA got about 10-15% more tg from building against a Vulkan SDK with NV_coopmat2. `GGML_VK_PREFER_HOST_MEMORY=1` lifted gpt-oss tg from 60.1 to 66.9 on GB10, a unified-memory device, so this may not carry over to a dGPU — [same](https://forums.developer.nvidia.com/t/vulkan-as-alternative-backend-for-llama-cpp/363516)
- A Level1Techs thread reports the opposite on a GTX 1080 Ti (Pascal): Vulkan decoded faster than CUDA on every model. That is old hardware, so it is not relevant to Blackwell — [Level1Techs](https://forum.level1techs.com/t/llama-cpp-on-a-gtx-1080-ti-vulkan-decoded-faster-than-cuda-on-every-model-tested-and-cuda-ran-near-cpu-speed/262067)
- 5060 Ti CUDA scoreboard entry (build 6002, Aug 2025, FA on): Llama 2 7B Q4_0 pp512 4195.5, tg128 93.5 t/s. Hardware Corner (Mar 2026): gpt-oss-20b MXFP4 tg 92.1 at 4K, 82.4 at 16K, 43.8 at 128K — [insiderllm 5060 Ti review](https://insiderllm.com/guides/rtx-5060-ti-local-ai-benchmarks/); scoreboard: [llama.cpp CUDA discussion #15013](https://github.com/ggml-org/llama.cpp/discussions/15013)
- NVFP4 timeline in mainline: dp4a kernel PR #20644 (2026-03-26), generic NVFP4 MMQ PR #21074 (2026-04-01), Vulkan NVFP4 PRs #21455/#21539 (April). Build b8967 (2026-04-29) "flips on native NVFP4 MMQ for sm_120". RTX 5090, Qwen3.6-27B-NVFP4: pp512 3295 → 5547 (+68%), tg128 73.7 → 73.6 (no change). The article contradicts itself on whether Blackwell-native PR #22196 was merged — [insiderllm FP4 guide](https://insiderllm.com/guides/fp4-inference-llamacpp-nvfp4-mxfp4/)
- NVFP4 GGUFs are not always smaller than Q4_K_M (a 27B upload is 19.6 vs 16.5 GB). Quality vs Q4_K_M is not settled, and one upload lost MTP acceptance until the MTP head was grafted back — [same](https://insiderllm.com/guides/fp4-inference-llamacpp-nvfp4-mxfp4/)
- Build flags: a Feb 2026 issue reports that `CMAKE_CUDA_ARCHITECTURES=120` builds failed in ptxas on the MXFP4 templates — [llama.cpp issue #19662](https://github.com/ggml-org/llama.cpp/issues/19662). `-DCMAKE_CUDA_ARCHITECTURES="sm_120"` is the wrong syntax ("Unsupported gpu architecture 'compute_sm_120'"). Use `120`, `120a` or `120f` — [llama.cpp issue #20195](https://github.com/ggml-org/llama.cpp/issues/20195). Forum users use `120a`/`120f` (or `121a-real` on GB10) for Blackwell-specific kernels, and CUTLASS FP4 code built with `120f` but not `120a` — [NVIDIA forum: Compiling llama.cpp](https://forums.developer.nvidia.com/t/compiling-llama-cpp/355864); [NVIDIA forum: NVFP4 native on Blackwell](https://forums.developer.nvidia.com/t/llama-cpp-nvfp4-native-support-on-blackwell/368430)
- Qwen4-35B-A3B on an RTX 5090 with mainline llama.cpp "1.1.0-dev", CUDA 13, sm_120: decode 198-239 tok/s, 32K prefill 8300 tok/s, cached TTFT 0.13 s. Strata v0.2.26 on the same card: 112-162 decode, 2845 prefill, and its prefix cache was ineffective (cached TTFT 15.5 s). On Strix Halo with ROCm, llama.cpp beat Strata too (974 vs 421 tok/s prefill) — [akitaonrails, 2026-12-04](https://akitaonrails.com/en/2026/12/04/llm-open-source-benchmark-qwen-4-35b-the-new-champion/)

### Inferences
- For Qwen4-35B-A3B on a 5060 Ti, expect CUDA decode about equal to Vulkan and CUDA prefill equal or somewhat higher. CUDA's clearer advantages are long context, MXFP4/NVFP4 MMQ, the CUDA-only features (MoE cache, see section 3) and ik_llama.cpp compatibility.
- Suggested build: `cmake -B build -DGGML_CUDA=ON -DCMAKE_CUDA_ARCHITECTURES=120a` (or `120f` if ptxas fails), with FA on (`-fa on`, the default "auto" picks it). CUDA graphs are on by default in the CUDA backend for single-GPU decode. GGML_NATIVE only affects the CPU code paths (Zen 5 AVX-512), so keep it on for a machine-specific build.
- The akitaonrails numbers suggest that llama.cpp vs Strata favours llama.cpp on prefill and prefix caching, which matters for agent use with 4 slots. The article does recommend Strata "Balanced" for 12-16 GB cards, because it streams cold experts from RAM instead of dropping to IQ3/2-bit. That is the one case where Strata may be competitive here, but no measured 16 GB run exists.

### Gaps
- No published 5060 Ti CUDA-vs-Vulkan llama-bench on the same build. The GB10 numbers are a proxy: GB10 is unified memory with 273 GB/s and different behaviour.
- Could not confirm whether Blackwell-native NVFP4 PR #22196 merged, or which `CMAKE_CUDA_ARCHITECTURES` value mainline docs officially recommend for sm_120 as of b13418.
- No measured gain for CUDA graphs vs no graphs on sm_120.

## 2. One process using CUDA (5060 Ti) and Vulkan (890M) together

### Takeaway
llama.cpp can be built with several backends at once (`-DGGML_CUDA=ON -DGGML_VULKAN=ON`) and then picks devices with `--device`/`-dev`, `--tensor-split` and `-sm layer`. No benchmark found shows whether a CUDA-plus-890M split beats 5060 Ti plus CPU for a 30B-A3B MoE. Real gains are unproven, and there are known device-priority pitfalls.

### Cited Findings
- A single CMake run can enable several backends, and devices are listed and chosen at runtime by backend and index (e.g. a CUDA device, then a Vulkan device) — [mintlify mirror of llama.cpp backends docs](https://mintlify.com/ggml-org/llama.cpp/concepts/backends); official build doc: [docs/build.md](https://raw.githubusercontent.com/ggml-org/llama.cpp/HEAD/docs/build.md)
- With both CUDA and Vulkan runtimes present, Vulkan can take priority or the wrong backend gets picked. Name devices explicitly — [LLamaSharp issue #1290](https://github.com/SciSharp/LLamaSharp/issues/1290); [Arch Wiki talk: llama.cpp](https://wiki.archlinux.org/title/Talk:Llama.cpp)
- Vulkan multi-GPU has no row split, only layer split. Multi-GPU over Vulkan trails ROCm by a wide margin on large models — [llama.cpp Vulkan discussion #10879](https://github.com/ggml-org/llama.cpp/discussions/10879)
- Mainline's default layer split runs devices serially during decode. It does not run them in parallel — [community guide via search, NVIDIA forum MTP thread](https://forums.developer.nvidia.com/t/mtp-llama-cpp-a-look-at-qwen3-6-27b/370298)

### Inferences
- The 890M reads the same LPDDR5X as the CPU, at about 120 GB/s theoretical, shared. Putting the routed experts on the 890M instead of the CPU swaps CPU matmul for iGPU matmul on the same memory. Decode is bandwidth-bound, so the gain is likely small. Prefill could gain, since the 890M does more matmul compute than the CPU. That gain has to be weighed against the GPU-to-GPU hop: with no peer path between CUDA and Vulkan, activations cross through host memory at every split.
- A simpler and tested option: `-ot exps=CPU`/`--n-cpu-moe` on a CUDA-only build, with the 890M left free (or kept as a separate Vulkan server for a second small model).
- "Vulkan for both devices" (one Vulkan build driving both the 5060 Ti and the 890M) is possible in principle, but loses CUDA's prefill and MoE-cache advantages.

### Gaps
- No benchmark found for a mixed CUDA+Vulkan split (dGPU plus AMD iGPU) in llama.cpp, nor for a Vulkan dGPU+iGPU split, on any MoE model. This has to be measured locally with `llama-bench -dev CUDA0,Vulkan0 -ts ...`.

## 3. MoE expert offload on 16 GB cards (--n-cpu-moe, -ot exps=CPU, MoE cache)

### Takeaway
A 35B-A3B model with attention, shared weights and KV on a 16 GB Blackwell/Ampere card and some experts in RAM decodes at about 35-80 tok/s, depending on how many expert layers stay on the GPU and on host RAM bandwidth. The newer CUDA-side MoE expert cache (`--moe-cache-mib`, `--moe-cache-cpu-share`, Oct-Nov 2026) adds 1.4-1.8x decode on 8-16 GB cards, with 1.38x reported on a 5060 Ti.

### Cited Findings
- Recipe: `-ngl 999 -ot "exps=CPU"` (or `--cpu-moe`), then move expert layers back to the GPU with `--n-cpu-moe N`. N counts from the highest-numbered layers. Use `-fit off` while tuning. Use larger `-b 4096 -ub 4096` for hybrid MoE, though a bigger ubatch costs VRAM for the compute buffer (2026-01-30) — [Doctor-Shotgun HF guide](https://huggingface.co/blog/Doctor-Shotgun/llamacpp-moe-offload-guide)
- 5060 Ti 16 GB, Qwen3.5-35B-A3B MXFP4_MOE (21.6 GB), `--n-cpu-moe 24`, Ryzen 7 9700X (DDR5), about 100K context: tg 44.3, pp 1154 t/s (r/LocalLLaMA, Feb 2026, build not stated) — [insiderllm 5060 Ti review](https://insiderllm.com/guides/rtx-5060-ti-local-ai-benchmarks/); [ai-radar.it](https://ai-radar.it/article/qwen-3-5-35b-moe-40-token-s-su-rtx-5060-ti-con-contesto-100k)
- 5060 Ti fully on GPU, Qwen3.6-35B-A3B UD-IQ3_S, llama.cpp b8838, q4_0 KV: 97 tok/s at short prompt, 46 tok/s and 1261 pp at about 108K (Apr 2026) — [insiderllm 5060 Ti review](https://insiderllm.com/guides/rtx-5060-ti-local-ai-benchmarks/)
- 5070 Ti 16 GB, Qwen3.6-35B-A3B: `--n-cpu-moe 20` gave 78.7 tg vs 51.2 with `--cpu-moe` (all experts on CPU). N=20 is suggested as the sweet spot for a 40-layer model on 16 GB (search snippet, primary post not read) — [jeanfbrito blog](https://jeanfbrito.github.io/posts/running-qwen3.6-35b-moe-rtx3060-ncmoe/)
- MoE cache: `--moe-cache-mib` (PR #29887, Oct 2026) keeps hot host-RAM experts in spare VRAM. `--moe-cache-cpu-share` (PR #30966, Nov 2026) sends a share of cache misses to the CPU to run in parallel. `scripts/moe-cache-tune.py` picks values. On an RTX 3060 12 GB (PCIe 3.0 x16, DDR4-2133) with Qwen3.6-35B-A3B UD-Q4_K_M, b12359: ncmoe 24 baseline tg 37.5 / pp4096 399 → ncmoe 27 + 2432 MiB cache + share 0.8: tg 55.7 / pp 424.7 (1.48x decode). Cache alone gave only +4.9%. The CPU share did most of the work. Owners in the PR report 1.38x on a 5060 Ti. Caveats: the tuner can OOM on near-full cards, and `--fit off` is needed (fit ignores the cache) — [insiderllm MoE cache on 3060, 2026-11-25](https://insiderllm.com/guides/llama-cpp-moe-cache-rtx-3060/)
- Another write-up: the MoE cache only applies to batches of 32 tokens or fewer. In one case tg rose 34.8 → 64.4 while pp fell 440.7 → 321.5 — [developersdigest](https://www.developersdigest.tech/blog/llama-cpp-moe-offload-n-cpu-moe-vs-moe-cache-2026); [runaihome](https://runaihome.com/blog/llama-cpp-v0-7-0-moe-cache-gpu-guide-2026/)
- Qwen4-35B-A3B architecture: 40 layers, 256 experts (8 routed plus 1 shared), only 10 full-attention layers with 2 KV heads (KV under 1 GiB at 131K q8_0). The 20B-param engram/per-layer n-gram table is a token lookup, so it can be mmapped on CPU with `-ot per_layer_token_embd=CPU` at no VRAM cost. Recommended quant for 16-18 GB GPUs is UD-IQ3_XXS, fully in VRAM. The article's matrix lists about 95-127 tok/s for llama.cpp on 16 GB cards, but no measured 16 GB run — [akitaonrails](https://akitaonrails.com/en/2026/12/04/llm-open-source-benchmark-qwen-4-35b-the-new-champion/)

### Inferences
- Two strategies for Qwen4-35B-A3B on this box:
  (a) **Fit in VRAM:** UD-IQ3_XXS (or a similar ~14 GB file) fully on the 5060 Ti, engram on CPU, q8_0 KV. This needs no PCIe traffic. Expect roughly 90-130 tok/s decode with MTP and prefill in the thousands of tok/s. The cost is quality: about 3-bit instead of Q6.
  (b) **Keep quality:** the current UD-Q6_K_XL (30.5 GB main shard) with `--n-cpu-moe N` (start near 20-24 of 40 and tune), the engram on CPU, plus `--moe-cache-mib`/`--moe-cache-cpu-share` from the tuner. Expect roughly 35-60 tok/s decode, still well above the current 25.6. The other data points used Q4-class files, and Q6 experts are about 1.5x larger, so expect the low end.
- The KV for Qwen4 is tiny (only 10 attention layers), so 256K context x 4 slots should fit in VRAM alongside the attention and shared weights.
- The LPDDR5X host (about 120 GB/s theoretical) is faster than the DDR4-2133 in the 3060 test, which favours a larger `--moe-cache-cpu-share`.

### Gaps
- No measured Qwen4-35B-A3B Q6 hybrid run on a 16 GB card. The numbers above come from Qwen3.5/3.6 at Q4/MXFP4.
- No gpt-oss-120b or GLM-4.5-Air 16 GB hybrid benchmark collected in this pass.

## 4. PCIe 4.0 x4 (OCuLink) impact

### Takeaway
With the model fully in VRAM, x4 barely affects decode. With experts in host RAM, decode also changes little (only activations cross the link), but prompt processing suffers. For batches of 32 tokens or more, llama.cpp copies the CPU-resident expert weights to the GPU, and a 4-lane link roughly halved PP in the one controlled test found.

### Cited Findings
- gpt-oss-120b partially offloaded, same RTX 3090 internal (x16) vs Thunderbolt 3 (x4-class) on an HP Z8 G4: pp2048 303.8 vs 140.5 tok/s, tg128 2.33 vs 2.27 — [slewsys gist](https://gist.github.com/slewsys/da27a118587b6a50abe1218c55f215a0); summarized in [popularai, 2026-10-29](https://www.popularai.org/p/egpu-local-ai-usb4-thunderbolt-oculink)
- Op offload: for prompt batches of 32 tokens or more (the default threshold), llama.cpp copies CPU-assigned weights to the GPU. `GGML_OP_OFFLOAD_MIN_BATCH` raises that threshold, and 32 is "probably too low" with low PCIe bandwidth. `-mg` picks the GPU used for it. The ik_llama.cpp equivalent is `-cuda offload-batch-size=N` — [Doctor-Shotgun HF guide](https://huggingface.co/blog/Doctor-Shotgun/llamacpp-moe-offload-guide)
- OCuLink docks such as the Minisforum DEG1 run PCIe 4.0 x4, the same as Thunderbolt 5 for GPU data. The guidance is to use an eGPU when the model stays in VRAM — [popularai](https://www.popularai.org/p/egpu-local-ai-usb4-thunderbolt-oculink); [computingforgeeks](https://computingforgeeks.com/best-oculink-egpu-mini-pc/)
- The MoE-cache tuner measured host-to-GPU uploads at 8.0 GiB/s on PCIe 3.0 x16 and CPU expert reads at 25.2 GiB/s on DDR4-2133. PCIe 4.0 x4 has the same nominal bandwidth (about 7.9 GB/s) as PCIe 3.0 x16 — [insiderllm MoE cache](https://insiderllm.com/guides/llama-cpp-moe-cache-rtx-3060/)
- An OCuLink user runs Qwen 3.6 35B MoE with partial CPU offload at "20+ TPS consistently, up to 40" (on 8 GB Vega 64 cards). No PP numbers — [Level1Techs OCuLink thread, Aug 2026](https://forum.level1techs.com/t/occulink-and-llama-cpp/253245)

### Inferences
- PCIe 4.0 x4 (about 7.9 GB/s) equals the PCIe 3.0 x16 of the 3060 MoE-cache test, so those 3060 results carry over to this link fairly well, apart from the GPU.
- With about 15 GB of Q6 experts in RAM, each op-offloaded ubatch has to stream about 2 s of weights over x4. PP for long prompts will then be limited to roughly `ubatch / 2 s` per ubatch: about 2000 tok/s at `-ub 4096`, but only about 250 tok/s at `-ub 512`. Large `-ub` (2048-4096) matters much more on x4 than on x16. Alternatively, raise `GGML_OP_OFFLOAD_MIN_BATCH` or use `--no-op-offload` so the CPU computes those experts, then measure which is faster.
- Strategy (a), fully in VRAM, is the one that avoids the OCuLink penalty entirely.

### Gaps
- No OCuLink-specific PP benchmark found, and none with a 5060 Ti. `--no-op-offload` behaviour was not documented in the sources read.

## 5. ik_llama.cpp for this setup

### Takeaway
ik_llama.cpp has strong hybrid CPU/CUDA MoE features and native W4A4 NVFP4/MXFP4 on sm_120. It is CUDA and CPU only (no Vulkan), and it does not list Qwen4 or engram/per-layer-embedding support. It warns against Unsloth `_XL` quants. For Qwen4-35B-A3B with engram and MTP today, mainline llama.cpp is the safer choice.

### Cited Findings
- README (news last updated 2026-11-17): MTP for GLM-4.x/5, Qwen 3.5/3.6/3.8 (standalone heads via `-md`) and Gemma 4. Only a `qwen4exp` architecture is listed, and engram/per-layer embeddings are not mentioned. Vision runs through llama-mtmd-cli/llama-server. Native W4A4 NVFP4 on sm_120/121 via `--nvfp4-precision` reportedly about doubles prefill over the int8 path, and MXFP4 can use it too. Vulkan, ROCm and Metal are unsupported. It recommends `-ot 'ffn_.*_exps=CPU'`, where the MoE combine then runs on the CPU, cutting CPU-to-GPU copies about 9x. Don't use `-rtr` with experts on CPU for k-quants, because it slows PP. Avoid Unsloth `_XL` files (f16 tensors). `-sm graph` plus partial offload can produce gibberish, worked around with `-cuda graphs=0`. Nov 16 2026: faster MoE decode on CPU — [ik_llama.cpp README](https://github.com/ikawrakow/ik_llama.cpp)
- The ik_llama.cpp op-offload threshold is set with `-cuda offload-batch-size=N`. `llama-sweep-bench` is the recommended tool for tuning — [Doctor-Shotgun HF guide](https://huggingface.co/blog/Doctor-Shotgun/llamacpp-moe-offload-guide)
- Mainline added draft-mtp speculative decoding in PR #22673 (July 2026, per a community guide) — [NVIDIA forum MTP thread](https://forums.developer.nvidia.com/t/mtp-llama-cpp-a-look-at-qwen3-6-27b/370298)

### Inferences
- With the current file (Unsloth UD-Q6_K_XL, engram, MTP), ik_llama.cpp is likely to fail or lack features. Trying it would mean an IQ_K requant without engram support, which conflicts with "keep llama.cpp, few moving parts". Recheck ik_llama.cpp only if mainline hybrid offload disappoints.

### Gaps
- No direct ik_llama vs mainline benchmark on sm_120 for a Qwen 35B-A3B hybrid found. Whether `qwen4exp` covers Qwen4-35B-A3B and its engram table is unconfirmed.

## 6. MTP speculative decoding and q8_0 KV on CUDA

### Takeaway
MTP works on CUDA in mainline (`--spec-type draft-mtp --spec-draft-n-max 2`), with 59-78% acceptance and about +40% decode reported for Qwen4-35B-A3B. q8_0 KV is the common choice on 16 GB cards and works with FA on CUDA.

### Cited Findings
- Qwen4-35B-A3B MTP head (about 2B) is embedded in the main GGUF. On an RTX 5090 (CUDA, sm_120), draft acceptance was 59-78.5% (2.17-2.47 tokens per step). On Strix Halo, MTP gave +40.5% (62.9 vs 44.8 tok/s) — [akitaonrails](https://akitaonrails.com/en/2026/12/04/llm-open-source-benchmark-qwen-4-35b-the-new-champion/)
- GB10, Qwen3.6-35B-A3B-MTP UD-Q4_K_XL: CUDA TG with MTP 96.0 vs 68.6 without (llama-bench, different harness), and comparable on Vulkan (94.2) — [NVIDIA forum Vulkan thread](https://forums.developer.nvidia.com/t/vulkan-as-alternative-backend-for-llama-cpp/363516)
- 5060 Ti, Qwen 3.8-27B dense IQ3_XXS with q8 KV and built-in MTP (n=2): about 29.8 tok/s at a 45.9K prompt (club-5060ti repo, Aug 2026). The insiderllm llama-server example uses `--cache-type-k q8_0 --cache-type-v q8_0`, though the quality cost was not measured — [insiderllm 5060 Ti review](https://insiderllm.com/guides/rtx-5060-ti-local-ai-benchmarks/)
- Speculative decoding helps mainly at single-stream concurrency. Spec decoding plus a multi-GPU split can over-allocate VRAM — [llama.cpp discussion #21975](https://github.com/ggml-org/llama.cpp/discussions/21975)

### Inferences
- With hybrid offload, MTP verification of 3 tokens per step reads the union of experts for those tokens, so the MTP gain may shrink relative to fully-in-VRAM runs. It should still help decode here.
- Qwen4's KV is small (10 attention layers), so q8_0 KV mostly buys room for one more expert layer on the GPU, not much more.

### Gaps
- No measured MTP acceptance or speedup for Qwen4 under partial CPU expert offload. No data on MTP combined with `--moe-cache-*`.
