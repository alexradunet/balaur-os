# llama.cpp Vulkan backend levers on Radeon 890M (gfx1150, RADV), December 2026

Scope: flag- and env-level levers for llama.cpp's Vulkan backend on balaur (Ryzen AI 9 HX 370, Radeon 890M, Mesa RADV 26.3.2, llama.cpp b13418 built at commit b06819177 on 2026-12-17). Model: Qwen4-35B-A3B abliterated, Unsloth UD-Q6_K_XL, arch `qwen4exp`.

Local facts, checked read-only on 2026-12-19:
- The GGUF reports `general.architecture = qwen4exp`. Its metadata has `attention.recurrent_layers`, `full_attention_interval`, `ssm.*`, `attention.indexer.*` (top_k sparse attention), `attention.compress_ratios`, `ple.*` and `nextn_predict_layers`. So this is a hybrid model: linear-attention/SSM layers, a full-attention layer every Nth layer with a sparse indexer, per-layer embeddings (the "engram" table) and MTP heads. Only the full-attention layers keep a KV cache.
- `llama-server --list-devices` shows `Vulkan0: AMD Radeon 890M Graphics (RADV STRIX1) (55296 MiB, 14950 MiB free)`.
- The server log (journalctl, current boot) shows `llama threadpool init, n_threads = 12`, `n_slots = 4, n_ctx_slot = 262144, kv_unified = 'true'`. Recent requests: prompt eval 203–384 tok/s (most 307–346), decode 23.3–30.5 tok/s with MTP, draft acceptance 0.58–0.82 (mean length 2.15–2.63).
- `llama-server --help` (b13418) defaults: `-fa auto`, `-b 2048`, `-ub 512`, `-t -1` (12 on this machine, the log shows), `--poll 50`. Flags present: `-ctk/-ctv`, `--no-host`, `-cmoe/-ncmoe`, `--spec-draft-n-max` (default 3), `--spec-draft-n-ubatch`, `--swa-full`.
- `vulkaninfo` is not installed, so extension support was not checked locally. The capability line for this exact chip comes from issue #32290 below.
- Side effect to know about: `git fetch --tags` ran in `~/.local/src/llama.cpp` to list upstream commits. That only updates remote refs; the checkout is still b13418.

## 1. Flash attention (-fa) on Vulkan / RDNA3.5

### Takeaway
In b13418, `-fa` defaults to `auto`. On Vulkan the auto probe should resolve to "on" (the Vulkan backend implements FLASH_ATTN_EXT with coopmat1 and scalar paths, both tuned for RDNA3 and UMA), so an explicit `-fa on` probably changes nothing. It is still worth pinning: it makes the choice explicit, and a quantized V cache requires it. Prompt processing on long prompts is where FA matters. On RDNA3.5, prefill uses the coopmat1 FA path and single-token decode uses the scalar path.

### Cited Findings
- Source (b13418, `src/llama-context.cpp`): `cparams.auto_fa = params.flash_attn_type == LLAMA_FLASH_ATTN_TYPE_AUTO`. Auto is resolved by a probe (`resolve(llm_fused_op_flash_attn_probe, cparams.flash_attn)`) that tests whether the device supports the op. Auto is also forced on when the V cache is quantized: "enabling flash_attn since it is required for quantized V cache". With `-fa off` plus a quantized V cache, the model fails to load. — local source, `~/.local/src/llama.cpp/src/llama-context.cpp` lines 338, 765, 4894–4901
- Source (b13418, `ggml-vulkan.cpp` `get_fa_tuning_params`): the path is `FA_COOPMAT2` if coopmat2, else `FA_COOPMAT1` if `coopmat1_fa_support`, else `FA_SCALAR`; and "scalar is faster than coopmat when N==1", so decode rows use the scalar FA shader. There is UMA-specific tuning: "Halves K/V re-reads; only wins on UMA", block_cols 16 for UMA with head dim >= 256, and K/V tiles staged in LDS on UMA. — local source, `ggml/src/ggml-vulkan/ggml-vulkan.cpp` ~lines 1427–1475, 1522–1557
- The 890M reports `matrix cores: KHR_coopmat` (older builds) and `KHR_coopmat_m1` (b12977 with Mesa 26.3.1), `int dot: 1`, `fp16: dot2`, `bf16: 0`, `warp size: 64`, `shared memory: 65536`, `uma: 1`, `rebar: 1`. So the coopmat1 FA and MMQ paths are active on this chip. — [llama.cpp issue #32290](https://github.com/ggml-org/llama.cpp/issues/32290)
- On an Intel Arc 140V iGPU (Vulkan, Nov 2026), b12374 roughly doubled pp4096 over b12123 (986 → 2,005 t/s), but only with `-fa 1`. With `-fa 0` it was +2%. In the old build `-fa 1` was slower than `-fa 0`; in the new build it is faster. This is Intel, not AMD; it shows how much the FA kernel state depends on the build. — [dev.to, maruhana](https://dev.to/maruhana/llamacpp-v1-on-an-integrated-gpu-long-prompts-read-about-2x-faster-and-the-moe-cache-lost-to-7af)
- On a Radeon 860M (RDNA3.5, same family) with Qwen3.6-35B-A3B UD-Q2_K_XL, Oct 2026: base pp512 312 / tg128 34.5 versus `-fa 0` at 309 / 34.8. FA makes no difference at short depth. — [demian63s/llama-amd-igpu-notes](https://github.com/demian63s/llama-amd-igpu-notes)
- The Strix Halo wiki says FA "may take a slight hit on small context performance" but recommends it "for long context and real world usage". It gives no numbers and is undated. — [strixhalo.wiki](https://strixhalo.wiki/AI/llamacpp-performance/)
- A community report on Strix Halo: FA roughly doubled prompt processing at ~128k context (435 vs 211 t/s), with decode about the same. This is a search-engine summary of a forum thread and was not verified first-hand. — [NixOS Discourse](https://discourse.nixos.org/t/how-to-llama-on-amd-strix-halo/74363?page=2)
- PR #34072 (merged 2026-12-12, in b13418) disables FA `q_in_regs` on *discrete* RDNA3 above head size 64. UMA is excluded by `!(device->architecture == AMD_RDNA3 && !device->uma && hsk > 64)`. — local git log `a96a04da0`; source line ~1450
- Older warnings that FA is "extremely slow on AMD Vulkan" come from early 2025, when Vulkan FA needed NVIDIA coopmat2 and otherwise fell back to the CPU. They are outdated. — [discussion #12629](https://github.com/ggml-org/llama.cpp/discussions/12629)

### Inferences
- `-fa auto` already ends up on, unless the probe fails because of the CPU-resident engram (`-ot per_layer_token_embd=CPU` does not touch attention tensors, so that is unlikely). Adding `-fa on` costs nothing and turns a silent fallback into a load error.
- At 256K context with long agent prompts, the FA prefill path (coopmat1, with KV interleave for RDNA3) carries most of the long-prompt cost. The ~340 tok/s seen is an average over prompts of 1–2.4K new tokens appended to long cached prefixes.

### Gaps
- No `flash_attn` resolve line could be found in the journal (the server runs at verbosity 3), so "auto → on" is inferred from the source, not seen. To confirm without a restart: the server's `/props` endpoint, or the startup log of the next restart at `-lv 4`.
- No published 890M FA on/off sweep at depth (`-d 32768+`) for a hybrid/sparse-attention model like qwen4exp.

## 2. Batch / ubatch (-b / -ub) and KV-cache quantization (-ctk/-ctv)

### Takeaway
`-ub` is the main lever for prompt speed. On RDNA3.5 iGPUs going from 512 to 1024 gives roughly 0 to +5% on MoE models. 2048 can help further at depth 0, but larger ubatches can trigger RADV "device lost" timeouts or slowdowns at long depth. It is worth a measured try of `-ub 1024` (then 2048) with `-b 2048`. KV quantization (`-ctk/-ctv q8_0`) is mainly a memory lever. For this hybrid model only the full-attention layers have a KV cache, so the speed effect should be small. Since PR #27703 (Oct 2026), f16 KV on AMD no longer has the strided-read slowdown that once made q8_0 faster at depth.

### Cited Findings
- On a Radeon 860M (RDNA3.5, RADV 26.0.8, Oct 2026, MoE Qwen3.6-35B-A3B Q2_K_XL): base `-ub 512` pp512 312 / tg 34.5; `-ub 256` 254 / 34.4; `-ub 1024` 311 / 34.8. pp512 can't show a gain from ub>512, because a 512-token prompt fits in one ubatch. `-b` was not tested. — [demian63s/llama-amd-igpu-notes](https://github.com/demian63s/llama-amd-igpu-notes)
- On Strix Halo (8065S, gfx1151, Vulkan, build 11552, Oct 2026): larger ubatch is faster at depth 0 (ub 128: 124 t/s; ub 512: 309 t/s for MiniMax-M2). At depth 32768 it collapsed (ub 512: 13.3 t/s) because of strided f16 KV reads, and long submissions tripped the amdgpu timeout ("device lost"). The same thread reported, without testing, "DeepSeek V4 Flash ... pp2048 at depth 32768 is 137.6 at ubatch 2048 [vs 107.7 pp512 at ub 512]. Larger is faster at every depth." Fixed by PR #27703: f16 KV with FA at d65536 went from 5.59 to 88.44 t/s and now matches q8_0. — [issue #30364](https://github.com/ggml-org/llama.cpp/issues/30364)
- PR #27703 ("copy strided f16 KV once on AMD so reads spread across memory channels", 2026-10-15) is in b13418. — local `git log b13418` → `733f57a99`
- Workaround in that issue: `amdgpu.lockup_timeout=60000` stops the device-lost crash when single submissions run long. — [issue #30364](https://github.com/ggml-org/llama.cpp/issues/30364)
- Another report (search summary, not opened): on RADV, `-b 2048 -ub 2048` reset the GPU at a 53,248-token ubatch boundary with FA on. Another: `draft-mtp` caused DeviceLost during *prompt* on RADV, because the MTP draft context decodes after every prefill ubatch. — [search results listing issue #27306](https://github.com/ggml-org/llama.cpp/issues/27306)
- `--moe-cache-fit` (PR #34318, after b13418) chooses `--batch-size` (at most 2048) and `--ubatch-size` from the compute-buffer cost, on the reasoning that "A prompt uploads the experts that it uses once per ubatch, so a larger ubatch is faster". That applies to CPU-hosted experts. On this setup all experts are on the GPU, so the effect would be smaller. On an Intel iGPU the MoE cache lost to full offload. — [PR #34318](https://github.com/ggml-org/llama.cpp/pull/34318), [dev.to](https://dev.to/maruhana/llamacpp-v1-on-an-integrated-gpu-long-prompts-read-about-2x-faster-and-the-moe-cache-lost-to-7af)
- PR #34153's numbers (RDNA2, scalar FA): q8_0 KV pp was about 1–3% below f16 (pp8192 2828 vs 2886), and tg about equal (88.0 vs 91.4). The two are about the same speed on current Vulkan FA; q8_0 does not speed things up. — [PR #34153](https://github.com/ggml-org/llama.cpp/pull/34153)
- PR #34153's notes on sparse FA: "With quantized K/V, sparse only breaks even around 16x (measured on RDNA3/RDNA4)". This model uses an indexer (sparse) attention, so a quantized KV cache could make the sparse-FA path *less* effective. — local source comment, `ggml-vulkan.cpp` line ~10418
- The model's own `-ctk` choice: the r9700 Vulkan issue above (7900 XTX, `-ctk q4_0 -ctv q4_0`) shows people do run quantized KV with MTP on RADV, but gives no speed A/B. — [issue #30638](https://github.com/ggml-org/llama.cpp/issues/30638)

### Inferences
- Try in this order: `-ub 1024 -b 2048`, then `-ub 2048 -b 2048`. Measure prompt speed on a real long prompt (>4K new tokens), not pp512. Expect 0–10%; the compute buffer grows roughly in proportion to ubatch. With MTP, watch for DeviceLost on long prefills (#27306), and consider `amdgpu.lockup_timeout` if it appears.
- `-ctk q8_0 -ctv q8_0` would roughly halve the full-attention KV memory, which matters at 256K × unified cache. Expect speed to be flat to slightly lower, and possibly worse for the sparse indexer path. Don't use it for speed. `--spec-draft-n-ubatch` (and `-ctkd/-ctvd`) are memory levers for the MTP context.

### Gaps
- No published RDNA3.5 numbers for `-ub 1024/2048` on prompts >2K tokens with a hybrid MoE, and no `-ctk q8_0` speed A/B on RADV in late 2026.
- Not checked whether a quantized KV works with qwen4exp's indexer/compressed attention on Vulkan.

## 3. Cooperative matrix, integer dot, RADV env vars and GGML_VK_* env vars

### Takeaway
On gfx1150 with Mesa 26.x, coopmat1 (KHR_cooperative_matrix, and now its maintenance1 extension, "KHR_coopmat_m1") and integer dot product are detected and used by default. No `RADV_PERFTEST` flag is needed, and none tested helps. On a sibling 860M, disabling coopmat costs about 23% of prompt speed, so the default is right. No GGML_VK_* env var is known to speed up this iGPU. Most are debug or "disable" switches. `GGML_VK_PREFER_HOST_MEMORY` and the memory switches are meant for memory placement, not speed on UMA.

### Cited Findings
- 890M capability line at b12977 with Mesa 26.3.1: `uma: 1 | rebar: 1 | fp16: dot2 | bf16: 0 | ... int dot: 1 | matrix cores: KHR_coopmat_m1`. The reporter thinks the change from `KHR_coopmat` to `KHR_coopmat_m1` is "the most plausible source of the pp512 jump", but did not test it. — [issue #32290](https://github.com/ggml-org/llama.cpp/issues/32290)
- 860M (RDNA3.5) env sweep, Oct 2026, MoE (pp512 / tg128): `GGML_VK_DISABLE_COOPMAT` 239 / 34.7 (vs ~312 / 34.5 base); `GGML_VK_DISABLE_FUSION` 300 / 33.2; `GGML_VK_DISABLE_MMVQ` 310 / 35.0; `GGML_VK_FORCE_MMVQ` 311 / 34.8; `GGML_VK_DISABLE_INTEGER_DOT_PRODUCT` no change; `RADV_PERFTEST=cswave32` pp512 334 vs 349 baseline (worse), tg unchanged; `RADV_PERFTEST=nogpl` no change. Decode stays near 35 t/s whatever is set, which the author puts down to memory bandwidth. — [demian63s/llama-amd-igpu-notes](https://github.com/demian63s/llama-amd-igpu-notes)
- The same notes profile MoE prompt processing: `MUL_MAT_ID` is 54.6% of the graph. In MoE decode, dense `MUL_MAT_VEC` is about 51% and expert `MUL_MAT_ID` about 21%, at an effective ~86–104 GB/s. — [demian63s/llama-amd-igpu-notes](https://github.com/demian63s/llama-amd-igpu-notes)
- The env vars in the b13418 Vulkan source (`grep GGML_VK_` in `ggml-vulkan.cpp`) include DISABLE_COOPMAT, DISABLE_COOPMAT2, DISABLE_INTEGER_DOT_PRODUCT, DISABLE_FUSION, DISABLE_MMVQ/FORCE_MMVQ, DISABLE/FORCE_STREAM_K, DISABLE_NARROW_MUL_MAT, DISABLE_GRAPH_OPTIMIZE, PREFER_HOST_MEMORY, DISABLE_HOST_VISIBLE_VIDMEM, ALLOW_SYSMEM_FALLBACK, ENABLE_MEMORY_PRIORITY (opt-in VK_EXT_memory_priority), KEEPALIVE (a thread that touches the GPU every N seconds), MAX_NODES_PER_SUBMIT, ASYNC_USE_TRANSFER_QUEUE, ALLOW_GRAPHICS_QUEUE, and PERF_LOGGER. — local source `~/.local/src/llama.cpp/ggml/src/ggml-vulkan/ggml-vulkan.cpp` (lines ~5226–5482, 6283, 18442)
- RDNA3/RADV-specific code paths in b13418: the cm1 MMQ "magic bias" is on only with the AMD proprietary driver ("faster on RDNA3 with the AMD proprietary driver, slower with RADV"). PR #33651 (merged 2026-12-09, in b13418) measured on this exact 890M: gemma-4-26B-A4B Q4_0 pp4096 526 → 567 (+8%). — [PR #33651](https://github.com/ggml-org/llama.cpp/pull/33651), local git log `9fb86cce2`
- For 780M (RDNA3 iGPU), pp fell 10–19% from b12845 to b12966 because of #32528 (Qwen3.5-35B-A3B Q4_K_M pp512 458.9 → 415.0, tg 29.75 → 29.67). #33651 fixes it for RADV, and that fix is in b13418. — [issue #33625](https://github.com/ggml-org/llama.cpp/issues/33625)
- `GGML_VK_PERF_LOGGER=1` and `RADV_DEBUG=shaderstats` are the profiling tools in community tuning work. The perf logger serializes ops, so only relative shares are meaningful. — [Level1Techs thread](https://forum.level1techs.com/t/profiling-and-tuning-llama-cpp-whisper-cpp-vulkan-shaders-on-amd-rdna-2-3-intel-arc-and-apus/261952), [demian63s notes](https://github.com/demian63s/llama-amd-igpu-notes)
- AMDVLK vs RADV on Strix Halo (Qwen3-30B-A3B UD-Q4_K_XL, `-fa 1 --mmap 0`): RADV pp512 755 / tg128 85.1 vs AMDVLK 742 / 81.8. At depth 130,560, RADV 17.2 / 12.5 vs AMDVLK 10.8 / 3.5. RADV is the right driver (undated, probably 2025). — [strixhalo.wiki](https://strixhalo.wiki/AI/llamacpp-performance/)

### Inferences
- Leave coopmat, int-dot and fusion at their defaults. Don't set `RADV_PERFTEST=cswave32` (measured worse on a sibling chip).
- `GGML_VK_PREFER_HOST_MEMORY` / `DISABLE_HOST_VISIBLE_VIDMEM` change where buffers are allocated (8 GB carve-out vs GTT). On UMA both are the same LPDDR5X, so no bandwidth gain is expected. They are only useful if allocation fails.
- `GGML_VK_KEEPALIVE=N` (seconds; added 2026-11-13 by PR #29267) is a debug aid for an Intel B70/Windows problem where idle VRAM was evicted. It "periodically submits a minimal GPU operation to help prevent idle GPU memory eviction" ([PR #29267](https://github.com/ggml-org/llama.cpp/pull/29267)). No evidence it helps on Linux UMA, and it does nothing for steady-state speed.
- Memory allocations have been high priority by default since PR #17624 (Dec 2025). `GGML_VK_PREFER_HOST_MEMORY` dates from Feb 2025 (PR #11592) and exists "to avoid VRAM allocation", so it is a memory-placement switch, not a speed one. — local `git log -S`

### Gaps
- No first-hand Mesa 26.3 release-note item found for gfx1150 compute or coopmat speedups. The `KHR_coopmat_m1` exposure is seen only through llama.cpp's capability line.
- `vulkaninfo` is not installed locally (it is in package `vulkan-tools`), so the extension list was not checked on this machine.

## 4. Vulkan changes after b13418, and whether to bump the tag

### Takeaway
On 2026-12-19, master was 88 tags ahead (b13506, 96 commits). The Vulkan commits since b13418 are small for this setup. The scalar FA tuning (#34153) targets GPUs *without* coopmat; on the 890M it would touch only the N==1 decode FA path, where its own microbenchmarks show +3–13%. Narrow-N int8 MMQ tiles (#34507) speed up batches of 9–32 tokens (+10–40% on a 7900 XTX), which matters for 4 parallel slots but not for single-stream MTP verification (2–3 tokens). The im2col fix (#34171) targets Qwen4's PLE conv, but Vulkan takes the fused depthwise-conv path, so it probably doesn't apply. A bump is low-risk but not worth doing for speed alone. The big gains (FA/KV-read fixes, magic-bias fix, coopmat_m1) are already in b13418.

### Cited Findings
- `git log b13418..origin/master -- ggml/src/ggml-vulkan` (2026-12-19): #34153 scalar FA for AMD RDNA; #34335 Q2_K mmvq; #34171 small im2col rows; #34424 cm2 alignment check; #34507 narrow-N tile configs; #35034 codegen labels; #34871 grow FA scratch buffer in 16 MB steps; #35014 disable shader compiler IR checks. — local git
- #34153: on RX 6800 XT (RDNA2, no coopmat), FA_EXT 1.76–2.20× faster; Qwen2.5-3B pp4096 +12.2%, pp8192 +19.1%, tg128 +1.4% (f16 KV). Decode-shape (nb=1) microbenchmarks: 1.13× (hsk 64) and 1.03× (hsk 128). The PR says it targets "AMD RDNA GPUs without cooperative matrix support" and asks for feedback from "RDNA 3/4 (non-coopmat)". It also dropped the `!uma` guard, so UMA chips take the same scalar tuning. — [PR #34153](https://github.com/ggml-org/llama.cpp/pull/34153)
- Source (b13418): decode rows (N==1) always use FA_SCALAR, even on coopmat devices: "scalar is faster than coopmat when N==1". — local source line ~1555
- #34507: int8 MMQ narrow-N tiles for RDNA 3/4. On a 7900 XTX, batches of 9–16 gain 31–41% and 20–32 gain 10–25%. N<=8 (mmvq) and MoE `MUL_MAT_ID` ops are "untouched". — [PR #34507](https://github.com/ggml-org/llama.cpp/pull/34507)
- #34171: "the qwen4exp PLE conv (IC*KH*KW = 4) used one workgroup for every 4 output values". Im2col for the Qwen4 PLE conv drops from 7895 to 262 µs on a 5090 (2048 tokens). — [PR #34171](https://github.com/ggml-org/llama.cpp/pull/34171)
- Source (b13418 `src/models/qwen4exp.cpp` ~1805–1820): with `cparams.fused_conv_2d_dw` the PLE conv uses `ggml_conv_2d_dw_direct`; im2col + mul_mat is only for "backends [that] have no dilated depthwise conv". The Vulkan backend's `supports_op` accepts GGML_OP_CONV_2D_DW for f32/f16/bf16 kernels with f32 input. — local source
- Other non-Vulkan commits since b13418 that matter here: #33562 "server: pause and recompute a request when the unified KV cache is full", #32358 "server: allow shared-prefix prompt across slots", #35001 "merge qkv_gate and ssm_beta_alpha for qwen35moe" (a different arch), #34318 `--moe-cache-fit`. — local `git log b13418..origin/master`
- History on this exact chip and model class: Radeon 890M, Qwen3.5-35B-A3B UD-Q4_K_M, `-ngl 99`. b10830 (Sep) pp512 251 / tg128 24.8; b12387 (Nov) 292.7 / 20.3 (regression); b12977 (Arch package, Mesa 26.3.1, Dec 14) **516.2 / 29.5**. Big swings come from both builds and Mesa. — [issue #32290](https://github.com/ggml-org/llama.cpp/issues/32290)

### Inferences
- A bump from b13418 to current master is not expected to move single-stream decode or prompt speed by more than a few percent. The most likely visible gain is with several slots decoding at once (#34507) and on long-context decode FA (#34153's nb=1 shapes). Re-measure after any bump, since 780M/890M regressions have come in before (#32290, #33625).
- Watch upstream for Vulkan MUL_MAT_ID (MoE prefill) work. That op is about 55% of MoE prefill on RDNA3.5 (860M profile), so it is where the next large prompt-speed gain would come from.

### Gaps
- No benchmarks of b13418 vs b13506 on RDNA3.5 coopmat devices for #34153 or #34507.
- Fusion and graph changes specific to qwen4exp (indexer, hyper-connections) on Vulkan after b13418 were not reviewed one by one.

## 5. Published benchmarks for comparison (890M / 860M / 780M / Strix Halo, MoE)

### Takeaway
The best comparison is issue #32290, on identical hardware (HX 370 + 890M, 48 GiB GTT, Mesa 26.3.1): Qwen3.5-35B-A3B UD-Q4_K_M (18.5 GiB) reaches pp512 516 / tg128 29.5 without speculative decoding (Dec 2026). balaur runs a heavier Q6_K_XL (30.5 GB shard on GPU) and gets about 22 tok/s raw and 25.6 with MTP. Scaled by bytes per token, that is roughly at the bandwidth limit, so decode has little headroom. Prompt speed at ~340 tok/s (vs 516 at Q4, pp512, empty context) is also within expectations for Q6_K plus long-context attention.

### Cited Findings
- 890M, Qwen3.5-35B-A3B UD-Q4_K_M, `-ngl 99`: b12977 pp512 516.23 ± 2.43, tg128 29.53 ± 0.05 (Mesa 26.3.1, kernel 7.3.5, Dec 14 2026). — [issue #32290](https://github.com/ggml-org/llama.cpp/issues/32290)
- 890M, gemma-4-26B-A4B QAT Q4_0: pp4096 567 t/s with #33651 (Mesa 25.2.8). — [PR #33651](https://github.com/ggml-org/llama.cpp/pull/33651)
- 780M (RDNA3 iGPU), Qwen3.5-MoE 35B-A3B Q4_K_M, `-fa 1`: pp512 458.9, pp2048 452.6, tg128 29.75 (b12845, Mesa 26.0.8). — [issue #33625](https://github.com/ggml-org/llama.cpp/issues/33625)
- 860M (RDNA3.5), Qwen3.6-35B-A3B UD-Q2_K_XL: pp512 312, pp2048 305, tg128 34.5. MTP `n-max 1` took decode from 33.0 to 41.2 t/s (+25%, 91% acceptance); `n-max 3`, `--spec-draft-p-min` and `ngram-mod` did not help. — [demian63s/llama-amd-igpu-notes](https://github.com/demian63s/llama-amd-igpu-notes)
- Strix Halo 8060S (RADV): Qwen3-30B-A3B UD-Q4_K_XL pp512 755 / tg128 85.1 (`-fa 1 --mmap 0`, undated). — [strixhalo.wiki](https://strixhalo.wiki/AI/llamacpp-performance/)
- Search summaries, not opened: Strix Halo Qwen3-30B-A3B Q4_K_M 843 pp512 / 73.7 tg128; Qwen3-30B-A3B Q4_K_M at 86.1 tg on Vulkan. — [search: strixhalo-homelab](https://raw.githubusercontent.com/kyuz0/strixhalo-homelab/HEAD/AI/llamacpp-performance.md)

### Inferences
- Rough decode-limit check: Q6_K_XL is about 6.6 bits per weight vs about 4.8 for UD-Q4_K_M, so bytes per token are about 1.35–1.4× higher. 29.5 / 1.37 ≈ 21.5 tok/s raw is the expected Q6 decode on this chip; balaur measures 22.2. **Raw decode is already at the hardware limit.** The levers left for decode are fewer bytes per token (a smaller quant) and better speculative acceptance.
- MTP tuning: balaur's logged acceptance varies from 0.58 to 0.82. The 860M data shows `n-max 1` at 91% acceptance giving +25%. Comparing `--spec-draft-n-max 1` with 2 is cheap and could gain a few percent on low-acceptance (creative/thinking) text.
- Prompt speed: 516 (Q4, pp512, empty) against 340 (Q6, appended to long cached prefixes) is consistent. Q6_K MMQ costs more than Q4_K, and attention cost grows with depth.

### Gaps
- No published 890M numbers for Q6_K/Q8 35B-A3B, for qwen4exp, or for gpt-oss-20b/120b on Vulkan in late 2026.

## 6. CPU threads (-t / -tb) with the GPU doing the work and the engram table on the CPU

### Takeaway
Threads are a minor lever. The only CPU-side work per token is the `get_rows` lookup into the mmapped engram table (a few rows per token) plus sampling and server overhead. The default of 12 threads is fine. Lowering `-t` (e.g. to 4–8) mostly frees CPU and power for other tasks. Bandwidth contention between CPU and iGPU on shared LPDDR5X is the only reason it might help decode a little. Nothing published measures this on Strix Point.

### Cited Findings
- The server log shows `llama threadpool init, n_threads = 12` (auto on 12C/24T). `--poll` defaults to 50 (busy-wait level). — local journal and `llama-server --help`
- The qwen4exp graph reads the PLE/engram table with `ggml_get_rows(ctx0, model.per_layer_tok_embd, rows)`, so the CPU-side op is a row gather, not a matmul. — local source `src/models/qwen4exp.cpp` ~line 1735
- `--moe-cache-fit` lowers threads to CPUs−2 only when a CPU share of expert compute is in use. It does not pick a CPU share "on an integrated GPU". — [PR #34318](https://github.com/ggml-org/llama.cpp/pull/34318)
- On an Intel iGPU, keeping experts in RAM (no cache) got 18.5 t/s decode vs 30.0 with full GPU offload. On shared memory, moving work to the CPU does not add bandwidth. — [dev.to](https://dev.to/maruhana/llamacpp-v1-on-an-integrated-gpu-long-prompts-read-about-2x-faster-and-the-moe-cache-lost-to-7af)

### Inferences
- `-t 4 -tb 4` (or 6) plus `--poll 0` could cut idle CPU spin and power with no measurable effect on tok/s. Test it; don't expect a speedup. Never move any MoE experts to the CPU (`-ncmoe`) on this UMA machine.
- The engram table is lazily mmapped from disk. On a cold page cache, first-touch reads (NVMe) can slow early prompts. That is outside the Vulkan backend and belongs to other researchers' scope.

### Gaps
- No measurements of `-t`/`--poll` effects on decode for a GPU-resident MoE on Strix Point.
