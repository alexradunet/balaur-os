# Strata and alternative inference engines vs llama.cpp (RTX 5060 Ti 16 GB, OCuLink Gen4 x4, 64 GB RAM), as of 2026-12-19

## 1. What is "Strata"?

### Takeaway
"Strata" in a local-LLM context is almost certainly **Niko1221/Strata** (MIT, first release 2026-09-24, ~66k GitHub stars, latest app 0.2.34 on 2026-12-18): a MoE-focused engine plus one-click app that places hot experts in VRAM, keeps all experts in RAM and runs uncached experts on the CPU. It is young, fast-moving (several releases a week), self-benchmarked, and has a noisy tracker. Two unrelated/derived projects share the name: **RustingStrata** (pure-Rust GGUF MoE engine, own license) and **Basalt** (a Blackwell fork of Strata).

### Cited Findings
- Niko1221/Strata: "Big AI models on any consumer hardware", MIT license, maintainer GitHub user Niko1221; OpenAI- and Anthropic-compatible API on localhost; image input; installers (Windows .exe, Linux AppImage, macOS .dmg), a curl install script + `strata launch`, build-from-source and Docker documented; no pip. Stats at fetch time: 66.1k stars, 12,101 commits, 1.7k issues — [GitHub README](https://github.com/Niko1221/Strata)
- Hardware listed: NVIDIA RTX 20/30/40/50, AMD RX 7700–7900, RX 9060/9070, AI PRO R9700, Ryzen AI Max, Intel Arc (Linux), Apple M1+, DGX Spark. Not a "run any GGUF" engine: a fixed list of model families (Qwen4-35B-A3B, Qwen3.8-Flash-Next, Hy4-Flash, Qwen3.6-35B-A3B, Inkling 2 Mini, etc.) in Strata's own packs (Qwen4-35B-A3B "Compact" 11.49 GB, "Balanced" 22.64 GB, "Ultra" 28.08 GB) plus selected Unsloth / ISTA-DASLab GSQ-RCO GGUFs — [GitHub README](https://github.com/Niko1221/Strata)
- Release cadence Dec 2026: 0.2.28 (Dec 5) … 0.2.34 (Dec 18). 0.2.29 added an MTP draft layer and opt-in DFlash2 drafting for NVIDIA CC 7.5+; 0.2.30 ships engine 0.1.79 for CUDA 12 and 13; 0.2.34 adds Radeon 890M/880M support for Qwen4-35B-A3B. Vendor numbers: RTX 5090 GSQ-RCO-Q4_K_S 10,759 tok/s prefill at 16K, 379 tok/s decode with draft — [Releases](https://github.com/Niko1221/Strata/releases)
- Architecture: GPU holds attention, routers, shared experts, KV cache and frequently used experts; RAM holds all experts; CPU computes uncached experts in parallel; a 28.8 GB n-gram lookup table on SSD. Since 0.2.16 it uses its own engine code instead of the llama.cpp/ggml matmul kernels it used before — [Atomic Chat guide](https://atomic.chat/blog/guides/strata-llm-inference-engine)
- Two separate binaries: `strata` (GGUF route) and `strata-q4-lite` (.strata packs); Docker image `ghcr.io/niko1221/strata:0.2.27-cuda13` — [Issue #7953](https://github.com/Niko1221/Strata/issues/7953)
- Tracker hygiene: owner closed >1,300 open issues/PRs as "not planned" in a 0.2.0-beta tracker reset (2026-10-19), "closed here does not mean rejected" — [Issue #3082](https://github.com/Niko1221/Strata/issues/3082)
- Quality trade-offs: "expert skipping" gave up to +31% speed but dropped identical answers vs llama.cpp from 10/20 to 6/20; "faster routing" +85% speed but 4/20 matched; routing mode removed from defaults after reports of repetitive answers; expert skipping made optional in 0.2.17 (2026-11-20). No independent security audit; its bundled coding agent can access files outside the current folder — [Atomic Chat guide](https://atomic.chat/blog/guides/strata-llm-inference-engine)
- Other "Strata"s: **RustingStrata** (Vasyl Trefilov, pure-Rust GGUF engine for MoE that doesn't fit VRAM, NVRTC runtime-compiled CUDA kernels, per-expert placement, OpenAI-compatible server, "RustingStrata License 1.0" — not OSI; forbids selling it as an engine) — [c2bio](https://www.c2bio.com/2026/12/rustingstrata-vs-llamacpp-running-qwen4.html); **Basalt** v0.5.7, a Blackwell fork of Strata with DFlash 2 drafter — [DEV/gshell](https://dev.to/gjstoychev/strata-basalt-vllm-and-llamacpp-on-two-rtx-5060-ti-k2e); johnsonhk88/strata-llm-inference-engine (launch-script wrapper only), mach10x/strata (fork), Cintu07/strata (unrelated Apache-2.0 research engine) — [search results / GitHub](https://github.com/Cintu07/strata)

### Inferences
- Given the user's model (Qwen4-35B-A3B) is an officially packaged Strata model and Strata is by far the most popular project of that name, Niko1221/Strata is the intended one. RustingStrata is a plausible second candidate if the user read the c2bio 5060 Ti post.
- Strata is an app + several engine binaries downloaded per GPU on first start, not a Fedora package; on balaur it would be a pinned download (AppImage/install script/container) — more moving parts and an un-pinnable "downloads the engine for your GPU" step.

### Gaps
- No Fedora-specific install notes found; unclear whether the engine binaries can be pinned with checksums without the launcher.
- Could not confirm whether Strata exposes a Vulkan backend (none mentioned); 890M support is via AMD (likely HIP) per 0.2.34 notes.

## 2. Strata vs llama.cpp head-to-head on 16 GB cards (the key question)

### Takeaway
Results are split and depend on which Strata path is used and how llama.cpp is tuned. Vendor-adjacent benchmarks show Strata 1.4–3.8x faster, but against **current llama.cpp with `--n-cpu-moe` + the new `--moe-cache-mib` GPU expert cache + MTP**, independent users on 16 GB cards (incl. one on exactly OCuLink Gen4 x4 and one on a 5060 Ti) got ~48–94 tok/s from llama.cpp vs 10–22 tok/s from Strata's "Balanced" pack; Strata's GGUF route was faster (~80–101 tok/s) but with high variance and bugs. For a single user on this card, a tuned llama.cpp gets the same order of speed; Strata's clearest wins are prompt processing / long-context TTFT and drafting.

### Cited Findings
- Atomic Chat (promotes Strata in its app) on RTX 4090 capped at 11,900 MiB: Inkling UD-IQ3_XXS Strata 0.2.21.1 53.6 tok/s decode / 1,053 tok/s pp16K vs llama.cpp b12679 14.1 / 403; Qwen IQ3_S Strata 32.4 / 2,509 vs llama.cpp 22.9 / 670 (Strata used 84 GB RAM vs 65 GB). Speculative decoding on for Strata Qwen runs. Caveat: simulated 12 GB card on 4090 bandwidth — [Atomic Chat](https://atomic.chat/blog/guides/strata-llm-inference-engine)
- **Issue #7953 (2026-12-04, open, no maintainer reply)** — RTX 3070 Ti 16 GB (modded) **eGPU over OCuLink Gen4 x4**, 24 GB single-channel DDR5 (~21.7 GB/s), Qwen4-35B-A3B at 128K ctx: llama.cpp build 12973 UD-IQ4_XS ~63 tok/s, UD-Q4_K_M ~48 tok/s (21.4 without moe cache), flags `n-cpu-moe=40, moe-cache-mib=8192, cache-type q8_0, spec-type=draft-mtp, spec-draft-n-max=2`; Strata 0.2.27 Balanced (.strata, `strata-q4-lite`) ~10 tok/s, prefill 60.9 tok/s. Same author on Strata's GGUF route (UD-Q4_K_XL, expert cache auto): 101.47 tok/s decode but 14.5 s TTFT on a 5-token prompt — [Issue #7953](https://github.com/Niko1221/Strata/issues/7953)
- In the same thread: **RTX 5060 Ti 16 GB, Linux**: Strata Compact 91.3 tok/s, Balanced 18.0 tok/s, run-to-run spread 86–150% on Balanced; llama.cpp control on 2x 5060 Ti 93.9 tok/s. RTX 4060 Ti 16 GB: Strata Balanced ~22 vs GGUF route 80–93 tok/s, MTP init OOM. RTX 4070: speed randomly 0.1/10/30 tok/s, `vram_reserve_mib` ignored. RX 7900 XTX: Balanced 9.3 vs GGUF route ~90 tok/s — [Issue #7953](https://github.com/Niko1221/Strata/issues/7953)
- **c2bio (2026-12-12), RTX 5060 Ti 16 GB, 32 GB RAM, Ubuntu, CUDA 12.8**, Qwen4-35B-A3B, llama.cpp master `6790357d4` built for sm_120a with `-ncmoe` only (**no `--moe-cache-mib`**): llama.cpp IQ4_XS -ncmoe 14: 57.4 tok/s gen, 1,527 tok/s pp (ub 2048); 4-prompt chat avg: llama.cpp IQ4_XS 52.6 (63.6 with MTP 2) vs RustingStrata IQ4_XS 65.4 (98.0 with calibrated MTP); Q4_K_XL llama.cpp 39.4/48.6 vs RustingStrata 55.2/79.7. llama.cpp at 128K ctx: 35.5 gen, 840 pp. Recommends IQ4_XS for 16 GB (code PPL 1.911 both, KLD 0.033 vs Q4_K_XL) — [c2bio](https://www.c2bio.com/2026/12/rustingstrata-vs-llamacpp-running-qwen4.html)
- Issue #3082 (V100 32 GB, Coder IQ1_M, Oct 2026): Strata ~2.4x faster writing and 2.9x faster prefill than llama.cpp with `--cpu-moe --moe-cache-mib 24000`; llama.cpp's cache ran ~10% slower than full-GPU and dropped sharply below 20 GB cache (23 tok/s at 16 GB, 5 at 8 GB); 50 graph splits/token vs Strata's 2 — [Issue #3082](https://github.com/Niko1221/Strata/issues/3082)
- Two 5060 Ti (Gen5 x8 each), 64 GB DDR5-6000, Qwen3.8-Flash-Next 125B IQ3_XXS (doesn't fit VRAM): single-user exact decode llama.cpp 53.1, Strata 66.9, Basalt 77.4 tok/s; with drafting Strata 93.4 (prose)/159.2 (JSON), Basalt 113.1/193.3 (llama.cpp had no drafter for it); 4.3K prefill llama.cpp 838 vs Strata 1,878 tok/s; TTFT after 126K prompt 153.4 s vs 36.3 s — [DEV/gshell, 2026-11-27](https://dev.to/gjstoychev/strata-basalt-vllm-and-llamacpp-on-two-rtx-5060-ti-k2e)
- llama.cpp `--moe-cache-mib`: upstream PR ggml-org/llama.cpp #29887 (am17an, port of qvac-fabric cache; reported merged ~2026-10-07), GPU cache for host-resident experts; PR's RTX 5090 test 2.20x at 89% hit rate; one 2x3090 PCIe 4 x8 report was slower with cache (11.89 vs 18.05 tok/s); multi-GPU in #30112; `auto` sizing exists only in the Unsloth fork (#251) — [search summary of PRs](https://github.com/ggml-org/llama.cpp/pull/29887); [unsloth fork #251](https://github.com/unslothai/llama.cpp/pull/251)

### Inferences
- For the user's exact setup (5060 Ti, OCuLink Gen4 x4, 64 GB dual-channel RAM — faster than the #7953 reporter's single-channel 24 GB), llama.cpp with IQ4_XS or UD-Q4_K_XL, `-ncmoe` tuned to fill VRAM, `--moe-cache-mib`, q8_0 KV and `--spec-type draft-mtp --spec-draft-n-max 2` should land roughly in the 50–65 tok/s decode range, ~1,000–1,500 tok/s prefill at ub 2048. Strata's best (GGUF route) may reach ~90–100 tok/s decode but with instability; its default "Balanced" pack was much slower on 16 GB cards in Dec 2026.
- Gen4 x4 (~7–8 GB/s) penalises any engine that streams experts over PCIe per token; engines that compute cold experts on the CPU (llama.cpp -ncmoe, Strata, RustingStrata) are less exposed than ones that copy experts to the GPU. Prefill with large ubatch does copy expert weights over the link, so prefill on OCuLink will likely be below the c2bio numbers.
- Strata's real edge is prefill/TTFT on long prompts (2–4x) and better drafters (DFlash2); for agentic use with big contexts this matters more than decode speed.

### Gaps
- No benchmark found on exactly 5060 Ti + OCuLink + 64 GB with both engines tuned (moe cache + MTP) side by side.
- No prefill numbers for llama.cpp in #7953; unknown how much OCuLink x4 cuts llama.cpp prefill vs a x16 slot.
- Could not verify #29887 merge date from the PR page itself.

## 3. Other engines on consumer Blackwell (sm_120) with MoE offload

### Takeaway
None of vLLM, SGLang, ExLlamaV3/TabbyAPI, TensorRT-LLM fits the "30 GB MoE on a 16 GB card, single user" case well: they are built for models that fit VRAM and for batching, and their CPU offload is bus-bound or CPU-compute-bound. KTransformers targets big-RAM workstations. ik_llama.cpp is the one alternative in the same niche as llama.cpp (same GGUF, single C++ build, hybrid MoE), with claimed but self-reported gains.

### Cited Findings
- vLLM: runs on 5060 Ti (sm_120) via official Docker images (0.30.0/0.32.0); on 2x 5060 Ti dense Qwen3.8-27B NVFP4 TP=2: 42.4 tok/s single user (64.8 prose / 116.4 JSON with MTP), vs llama.cpp tensor split 40.3 (55.5/100.8); 4 users with 4.3K prompts vLLM 94–120 total vs llama.cpp 49–58; MTP changed answers in 3–4/10 for vLLM, 0/10 for llama.cpp — [DEV/gshell](https://dev.to/gjstoychev/strata-basalt-vllm-and-llamacpp-on-two-rtx-5060-ti-k2e)
- vLLM CPU offload is bus-limited: UVA backend reads offloaded bytes over the interconnect each forward pass; offloading always-read weights caps single-stream decode near ~3 tok/s; recommend `--cpu-offload-params experts` — [particula.tech](https://particula.tech/blog/vllm-cpu-offload-not-working); an RFC for incremental expert offload with GPU cache is still an RFC — [vLLM #38256](https://github.com/vllm-project/vllm/issues/38256); HF expert-offload test reached 20.1 tok/s decode (different, larger model) — [HF blog](https://huggingface.co/blog/moe-expert-streaming)
- ExLlamaV3/TabbyAPI: recommended for NVIDIA RTX 30/40/50 when model + KV fit in VRAM, best quality-per-bit (EXL3) — [bestllmfor](https://bestllmfor.com/guides/exllama-vs-vllm-vs-llama-cpp); offloaded MoE experts are computed on CPU, decode fell from ~57 tok/s at 25% CPU-resident experts to ~11 tok/s at 80% (2x3090) — [club-3090 PR #1343](https://github.com/noonghunna/club-3090/pull/1343)
- ik_llama.cpp: README claims native NVFP4 tensor-core support on Blackwell sm_120/121 and ~9x fewer CPU→GPU copies for CPU-resident experts; one 2x RTX PRO 6000 + EPYC Kimi-K2.6 test: ik 18.6–20.9 tok/s vs mainline 15.4 (Q4_X) — [ik_llama.cpp README](https://github.com/ikawrakow/ik_llama.cpp); [loftllc](https://loftllc.dev/en/docs/tech/llm-research/kimi-k2-6-local-inference-benchmark/); some users report it slower than mainline for some workloads — [ramgpt](https://ramgpt.org/articles/llama-cpp-vs-ik-llama-cpp-fork-drama-performance/)
- KTransformers v0.6.2: hybrid CPU/GPU via SGLang, validated on 8x RTX 5090 (sm_120); new AVX2/AVX-VNNI RAWINT4 MoE backend for consumer CPUs without AVX-512/AMX; `--kt-num-gpu-experts` controls experts on GPU; primary consumer target RTX 4090 24 GB, aimed at hundreds of GB RAM — [KTransformers releases](https://github.com/kvcache-ai/ktransformers/releases); [DataCamp](https://www.datacamp.com/tutorial/ktransformers-tutorial)
- Basalt (Strata fork for Blackwell): 14–18% faster than Strata exact, 21–44% with drafters, on 5060 Ti x2 — [DEV/gshell](https://dev.to/gjstoychev/strata-basalt-vllm-and-llamacpp-on-two-rtx-5060-ti-k2e)
- RustingStrata: 1.25–2x llama.cpp (without moe cache) on a 5060 Ti; `cargo build`, NVRTC; restrictive custom license — [c2bio](https://www.c2bio.com/2026/12/rustingstrata-vs-llamacpp-running-qwen4.html)

### Inferences
- Install footprint: llama.cpp / ik_llama.cpp = one C++ build (CMake + CUDA toolkit, `CMAKE_CUDA_ARCHITECTURES=120a`), pinnable by commit; vLLM/SGLang/KTransformers/TabbyAPI = Python + PyTorch + CUDA wheels (GBs) or Docker; Strata = launcher downloading per-GPU engine binaries, or Docker; RustingStrata = Rust toolchain build. On balaur's "few moving parts" rule, llama.cpp (already in use, Vulkan) is the clear fit; switching to its CUDA backend is a rebuild flag, not a new stack.
- vLLM/SGLang only pay off for concurrent users or models that fit VRAM (e.g. a dense ~14B or a smaller MoE in NVFP4); ExLlamaV3 only for models that fit in 16 GB.
- AMD iGPU (890M) use alongside: llama.cpp can build CUDA + Vulkan backends together; Strata 0.2.34 claims 890M support but not mixed NVIDIA+AMD in one model.

### Gaps
- No TensorRT-LLM data for consumer sm_120 single-user MoE offload found (not searched deeply; it has no CPU expert offload as far as found).
- No SGLang standalone numbers on a 5060 Ti.
- No ik_llama.cpp vs mainline numbers on a single 16 GB Blackwell card with Qwen4-35B-A3B.
- Whether Fedora's packaged llama-cpp includes CUDA (likely not, CUDA is non-free) was not verified here.

## Bottom line (for the report writer)

### Takeaway
Yes: llama.cpp (CUDA build, sm_120) can achieve results similar to Strata for one user on this card for decode — expect ~50–65 tok/s with `-ncmoe` + `--moe-cache-mib` + MTP on IQ4_XS/Q4_K_XL — while Strata's fastest path can be ~1.5x quicker on decode and 2–4x on long-prompt prefill but is a young, fast-churning, self-benchmarked app with documented instability on 16 GB cards. Keep llama.cpp; revisit Strata (or Basalt/RustingStrata) only if long-context prefill becomes the bottleneck.

### Cited Findings
- See sections 2 and 3: [Issue #7953](https://github.com/Niko1221/Strata/issues/7953), [c2bio](https://www.c2bio.com/2026/12/rustingstrata-vs-llamacpp-running-qwen4.html), [DEV/gshell](https://dev.to/gjstoychev/strata-basalt-vllm-and-llamacpp-on-two-rtx-5060-ti-k2e), [Atomic Chat](https://atomic.chat/blog/guides/strata-llm-inference-engine)

### Inferences
- Recommended llama.cpp starting point (from the two 16 GB Qwen4 reports): `-ngl 99 -fa on --n-cpu-moe <tune 10–24> --moe-cache-mib <a few GB> -ctk q8_0 -ctv q8_0 -ub 2048 -b 2048 --spec-type draft-mtp --spec-draft-n-max 2`, IQ4_XS quant; sweep `-ncmoe` with llama-bench. The user's current UD-Q6_K_XL (~30 GB) would push more experts to RAM and be slower than IQ4_XS/Q4_K_XL.

### Gaps
- All numbers are single-user community reports from Nov–Dec 2026; none on the exact hardware with both engines fully tuned.
