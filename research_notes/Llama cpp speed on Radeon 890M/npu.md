# Using the XDNA2 NPU (Ryzen AI 9 HX 370) on Linux for LLM work, December 2026

Researched 2026-12-19. Local facts below come from read-only commands on balaur. Web facts are cited inline. Numbers from vendors or project authors are their own measurements unless marked otherwise.

**Local state (read-only checks, 2026-12-19):**
- `/dev/accel/accel0` exists (root:render, mode 0666). The `amdxdna` module is in-tree in kernel 7.3.9-300.fc45. `/sys/bus/pci/drivers/amdxdna/*/fw_version` = **1.1.2.64**. linux-firmware-20261124. The NPU sits idle in D3hot.
- **XRT is not installed:** no `/opt/xilinx`, no `xrt*` rpm, and `dnf list --available 'xrt*' '*xdna*' 'fastflowlm*'` finds nothing in the F45 repos.
- **`lemonade-server` 11.5.2-1.fc45 IS in the Fedora 45 repos** (`dnf info`). The earlier researcher seems to have missed this.
- RAM: 54 GiB usable, about 40 GiB in use and about 13 GiB available while llama-server runs. GTT is 49.4 GB. `ulimit -l` = 8192 KB, the 8 MB default, which is too low for XRT (see below).
- The CPU has `avx512_vnni`, which FLM 1.0.16 requires for some models.
- `/proc/cmdline` has no `amd_iommu=off`, which would disable the NPU, so that is fine.

## Q1: Does llama.cpp have, or have in progress, an NPU backend for XDNA/XDNA2?

### Takeaway
Upstream llama.cpp has no XDNA backend. The feature request (#21725) is still open, with no maintainer reply and no linked PR. Out-of-tree work exists. The most mature is **zest** (formerly `ggml-xdna`), which loads into a stock llama.cpp via `GGML_BACKEND_PATH` and offloads dense prefill matmuls only. Its own measurements show **no gain, or a loss, on MoE models like Qwen 35B-A3B**, because the NPU cannot run the expert matmuls. So none of these would speed up balaur's Qwen4-35B-A3B.

### Cited Findings
- llama.cpp issue #21725, "Feature Request: XDNA backend", was opened 2026-04-10. It is open, labelled `enhancement`, with no maintainer comments and no linked branches or PRs. It proposes a `ggml-xdna` backend that offloads `GGML_OP_MUL_MAT` through XRT and IRON-compiled xclbins. On Oct 31 a user asked for "actual progress", not forks — [llama.cpp #21725](https://github.com/ggml-org/llama.cpp/issues/21725)
- In that thread, nipegun (Ryzen AI 7 PRO 350, XDNA2, Dec 10, 2026, fork backend "XDNA0") posted `llama-bench` results:
  - Qwen3.5-9B Q8_0: pp512 XDNA 335 vs Vulkan 189 t/s; tg64 XDNA 7.0 vs Vulkan 8.9 t/s.
  - **Qwen 35B-A3B Q4_K_M: pp512 XDNA 182 vs Vulkan 244 t/s; tg64 XDNA 9.5 vs Vulkan 23.7 t/s.**
  - Perplexity on the 35B worsened from 4.1028 to 4.2035 (90% top-1 agreement) — [llama.cpp #21725](https://github.com/ggml-org/llama.cpp/issues/21725)
- In the same thread, an IRON-based Llama 3.2 1B decoded at about 4 tok/s, against about 61 tok/s for FastFlowLM on a Strix Halo NPU. The commenter takes this to show how much kernel fusion matters — [llama.cpp #21725](https://github.com/ggml-org/llama.cpp/issues/21725)
- **Zest (Cyronius/ggml-xdna, now github.com/Cyronius/zest), last push 2026-11-22, 9 stars.** It offloads eligible matmuls in prompt chunks of 1,024 tokens or more to the NPU. Vulkan keeps attention, small chunks and decode. Its README says "has not shown a decode benefit". It is pinned to llama.cpp **b12109**, and the add-on "must stay with that build". (balaur runs b13418.) — [zest README](https://github.com/Cyronius/ggml-xdna)
- Zest prefill on Strix Point, HX 370 + 890M, **Windows** via Lemonade, v0.3.0 (2026-11-21):
  - Qwen3-4B Q4_K_M: 454 → 673 t/s (1.48×).
  - LFM2.5-2.6B Q8_0: 879 → 1,391 t/s (1.58×).
  - Earlier build: Qwen3.8-27B UD-IQ3_S 50 → 74 t/s (1.54×), and 1.90× on a 2,048-token prompt.

  — [zest README](https://github.com/Cyronius/ggml-xdna)
- Zest on Strix Halo, Arch Linux, kernel 7.2, XRT 2.21.75, llama.cpp b10944, 2,048-token prompt:
  - Qwen3-Coder-30B-A3B Q4_K_M: 1,713 → 1,651 t/s (0.96×).
  - **Qwen3.6-35B-A3B UD-Q4_K_XL: 1,352 → 1,286 t/s (0.88–0.96×).**
  - The guide's explanation: "The NPU can't run the expert step, which is nearly half of such a model's prompt work, so it gets only the attention and router weights."

  — [zest technical guide](https://github.com/Cyronius/zest/blob/main/docs/technical-guide.md)
- Zest's CPU sensitivity: the add-on's work between NPU calls runs on the CPU. On Qwen3.6-35B-A3B, a concurrent 23-core job cut it to 0.67–0.81×. The authors have not run Strix Point under Linux themselves. A third party (Nulifyer) ran an earlier Linux port on an HX 370 under Ubuntu and reported faster prompts, but I could not fetch their page — [zest technical guide](https://github.com/Cyronius/zest/blob/main/docs/technical-guide.md)
- Zest on Linux needs the in-kernel `amdxdna`, XRT with its NPU plugin (Ubuntu `libxrt-npu2`, Arch `xrt xrt-plugin-amdxdna`) and memlock set to unlimited. On Linux there is no 20 GB cap on its weight copies, and it keeps **extra converted weight copies in RAM** — [zest technical guide](https://github.com/Cyronius/zest/blob/main/docs/technical-guide.md)
- Other forks: xdna.cpp (XDNA1 only, Q4_0 decode GEMV), pbonnard/llama.cpp (XDNA1), OllamaAMDNPU (XDNA2 proof of concept, MUL_MAT via XRT) and NPU_GPU_cohercer (out-of-tree plugin for Krackan) — [xdna.cpp](https://github.com/random-unknown-username/xdna.cpp), [OllamaAMDNPU](https://github.com/BrandedTamarasu-glitch/OllamaAMDNPU), [NPU_GPU_cohercer](https://github.com/Seza007/NPU_GPU_cohercer)

### Inferences
- For balaur's model (Qwen4-35B-A3B MoE, UD-Q6_K_XL, MTP, engram), no llama.cpp NPU path helps:
  - **Zest:** its own MoE measurements are 0.88–0.97× on a much faster Strix Halo GPU. It is pinned to a llama.cpp roughly 1,300 builds older than b13418, which may not support Qwen4 or engram. Its CPU-side work would also compete with the 21.8 GB engram table's CPU lookups.
  - **nipegun fork:** its 35B-A3B numbers lose to Vulkan on both prefill (−25%) and decode (−60%).
- The ceiling for MoE prefill offload in llama.cpp is low until someone writes an NPU `MUL_MAT_ID` (expert) kernel. Nobody has.

### Gaps
- No Linux Strix Point measurements of zest from its authors. Nulifyer's HX 370 Linux notes ([link](https://github.com/Nulifyer/llama-xdna-hybrid/blob/main/docs/Linux.md)) failed to load.
- Whether zest supports Q6_K / UD-Q6_K_XL tensors is not stated. Tested types: Q8_0, Q4_K_M, UD-IQ3_S, UD-Q4_K_XL.

## Q2: AMD's hybrid flow (NPU prefill + iGPU decode, OGA / Ryzen AI SW) on Linux

### Takeaway
It does not work on Linux. Ryzen AI Software 1.9.0 (Nov 2026) is Ubuntu 24.04-only and NPU-only on Linux. Its docs say "Linux does not support Hybrid flow", and it runs only AMD's prequantized ONNX models (e.g. Phi-3.5-mini). There is no GGUF or llama.cpp path and no Fedora support. The nearest thing to NPU-accelerated MoE prefill on Linux is FastFlowLM running its own copy of Qwen4-35B-A3B fully on the NPU (see Q3).

### Cited Findings
- Ryzen AI 1.9.0 on Linux:
  - Supported OS: Ubuntu 24.04 LTS only.
  - Kernel ≥ 6.10. Installs XRT 2.26 and the amdxdna plugin. Python 3.12. 64 GB RAM recommended.
  - LLMs run through the "NPU-only flow". Linux examples support only that flow.

  — [Ryzen AI Linux docs](https://ryzenai.docs.amd.com/en/latest/linux.html)
- "Linux does not support Hybrid flow", and "model generation is not supported in this release", so only prequantized models work. Example: Phi-3.5-mini-instruct with a 128-token prompt had about 170 ms TTFT (about 754 t/s prefill), about 49.1 t/s decode and a 3.5 GB working set. No OpenAI server is mentioned — [Ryzen AI LLM on Linux](https://ryzenai.docs.amd.com/en/latest/llm_linux.html)
- The 1.9.0 release notes are dated Nov 02, 2026 — [Ryzen AI 1.9.0 PDF](https://ryzenai.docs.amd.com/_/downloads/en/latest/pdf/)
- On Windows, the hybrid OGA flow is for Strix Point and Krackan only — [Ryzen AI OGA hybrid](https://ryzenai.docs.amd.com/en/latest/hybrid_oga.html)
- FLM 1.0.16 (12 Dec 2026) added an `oga-hipep` **GPU** backend on Linux as a preview. It is GPU-only (ROCm HIP EP) and includes `qwen4-oga-hipep:35b-a3b`, which needs hip-ep 0.5.4. It is not an NPU+GPU hybrid — [FLM releases](https://github.com/ROCm/FastFlowLM/releases), [igorslab](https://www.igorslab.de/en/amd-fastflowlm-1-0-16-gpu-accelerated-ai-inference-ryzen-ai-linux/)

### Inferences
- Without Linux hybrid support, OGA cannot hand NPU prefill to llama.cpp's Vulkan decode. The two would be separate processes with separate weight copies and no shared KV cache.

### Gaps
- No AMD roadmap date for hybrid on Linux.
- No measurements of `oga-hipep` on the 890M, and no confirmation that ROCm HIP works on gfx1150 under Fedora for it.

## Q3: FastFlowLM, Lemonade, Ryzen AI SW on Linux: models, speeds, API, side-model use

### Takeaway
FastFlowLM (FLM) is now a serious NPU runtime and no longer just "small models only":
- FLM 1.0.15/1.0.16 (Dec 2026) run **`qwen4:35b-a3b` fully on the NPU**: about 14.8 t/s decode and **about 900–1,180 t/s prefill** on Strix Halo Linux. There is also a DFlash2 speculative variant averaging 2.7× decode.
- It serves OpenAI- and Anthropic-compatible APIs.
- But it runs only FLM's own converted models (not balaur's abliterated GGUF, MTP or engram). Its decode is slower than balaur's iGPU. The full model pins 22.2 GB of RAM that balaur doesn't have free alongside llama-server.

Realistic NPU uses on balaur are small side models: whisper speech-to-text, embeddings, a small fast assistant. These leave the iGPU's compute free but share memory bandwidth.

### Cited Findings
**FLM status and licensing**
- FLM gained native Linux support with release 0.9.35 (Mar 2026). It runs on XDNA2 only: Strix Point, Strix Halo, Krackan, Gorgon — [Phoronix](https://www.phoronix.com/news/AMD-Ryzen-AI-NPUs-Linux-LLMs), [FLM install_lin.md](https://github.com/ROCm/FastFlowLM/blob/main/docs/docs/install_lin.md)
- The FLM NPU backend design, engine libraries, NPU kernels and weight converter were published in `flm-dev-kit` (reported 2026-12-04). The NPU firmware is still a binary blob — [Phoronix](https://www.phoronix.com/news/FastFlowLM-Fully-Open-Source) (403 on fetch; via search snippet), [Neoteo](https://www.neoteo.com/en/fastflowlm-npu-backend-source-whats-open-in-flm-dev-kit-and-what-isnt)

**FLM release history (newest first)**
- **v1.0.16 (12 Dec 2026):**
  - `qwen4-lowmem:35b-a3b` pins 4.0 GB of NPU memory, against **22.2 GB for `qwen4:35b-a3b`**.
  - `qwen4-dflash2:35b-a3b` is a speculative variant, about 2.7× decode.
  - Also added: `whisper:medium`, `cohere-transcribe2:nano`, `gemma4-mtp:e4b`.
  - `oga-hipep` now runs on Linux.
  - Some models need AVX-512 VNNI.

  — [FLM releases](https://github.com/ROCm/FastFlowLM/releases)
- **v1.0.15 (7 Dec 2026):**
  - Added `qwen4:35b-a3b` (vision, tools). It needs about 25 GB of memory, and "64 GB of RAM or more" is recommended.
  - Added the Anthropic Messages API and the OpenAI Responses API.

  — [FLM releases](https://github.com/ROCm/FastFlowLM/releases)
- **v1.0.14:** Inkling-2-Mini (26.4B MoE) decodes 11.6 t/s at 1k context.
- **v1.0.12:** Embedding tables are memory-mapped, and the Whisper encoder is about 3× faster.
- **v1.0.10:** Whisper WER improved from 7.2% to 3.1%, and a Lemonade-on-Linux launch bug was fixed.

  — [FLM releases](https://github.com/ROCm/FastFlowLM/releases)

**Qwen4-35B-A3B on the NPU (FLM benchmark page)**

Strix Halo (Ryzen AI MAX+ PRO 395, 128 GB), Linux, FLM v1.0.17, `flm bench`:

| Variant | Decode, 1k → 32k | Prefill, 1k / 2k / 32k |
|---|---|---|
| `qwen4:35b-a3b` | 14.9 → 13.9 t/s | 903 / 1,180 / 854 t/s |
| `qwen4-lowmem` (CPU experts) | about 15.1 t/s | about 390–414 t/s |

- On Krackan (Ryzen AI 7 350, 24 GB), `qwen4-lowmem` decodes at 14.2 t/s and prefills at 154–160 t/s. The page notes that `qwen4:35b-a3b` "pins 22.2 GB for the NPU and does not fit in 24 GB RAM".
- `qwen4-dflash2` decode, mean over 5 prompts: 14.8 → 40.0 t/s (2.70×). Over 27 prompts: 28.5 t/s mean, ranging 1.14× to 3.7×.

— [FLM Qwen4 results](https://fastflowlm.com/docs/benchmarks/qwen4_results/)

**Other FLM numbers and features**
- Site claims (not independently verified):
  - GPT-OSS-20B at 19 TPS on a Ryzen AI 7 350 with 32 GB. Llama 3.2-3B at 28 TPS. Llama 3.2-1B at 66 tok/s on an HX 350.
  - "< 2 W (CPU+NPU)" against a "~25 W GPU baseline". "67.2× less energy per token than the integrated GPU".
  - Context "up to 256k".
  - An OpenAI-compatible API via `flm serve`.
  - Whisper ASR and an embedding model on the NPU. Reranking is not mentioned.

  — [fastflowlm.com](https://fastflowlm.com/), [FLM benchmarks](https://fastflowlm.com/benchmarks/)
- An independent measurement on Strix Point (Ryzen AI 9 365, Windows, FLM 0.9.45, Jul 2026) of `qwen3.5:9b`:
  - About 290–348 t/s prefill and about 4.1–5.4 t/s decode.
  - Effective decode bandwidth about **21.9 GB/s** — far below the memory's peak, so the NPU path, not DRAM, is the bottleneck.
  - TTFT about 95–100 s at 32k context.
  - NPU TOPS is "not the limiting factor"; dispatch, data movement and fusion are.

  These are older figures (pre-1.0) — [FLM #636](https://github.com/ROCm/FastFlowLM/issues/636)

**Lemonade**
- Lemonade can run FLM on the NPU on Linux and switch between FLM, OGA and GGUF (llama.cpp) models in one server. Its systemd unit sets `LimitMEMLOCK=infinity`. Its guide lists Ubuntu, Debian and Arch, with source builds for "other distributions" — [Lemonade FLM Linux guide](https://lemonade-server.ai/flm_npu_linux.html), [Lemonade server spec](https://github.com/Mintplex-Labs/lemonade-sdk/blob/main/docs/server/server_spec.md)
- Lemonade 10.1 shipped an AppImage, an Ubuntu PPA and a Fedora RPM. The Fedora package review (bug 2453414) is now CLOSED, and **`lemonade-server` 11.5.2 is in the Fedora 45 repos** (local `dnf info`) — [Phoronix Lemonade 10.1](https://phoronix.com/news/lemonade-10.1-released), [RHBZ 2453414](https://bugzilla.redhat.com/show_bug.cgi?id=2453414)
- Lemonade issue #1315 (Fedora 43, HX 370, Mar–Jul 2026) records the pain on that hardware:
  - The poster built XRT and the plugin from source and wrapped `flm` with `LD_LIBRARY_PATH`.
  - The 8 MB memlock caused misleading XRT mmap errors.
  - Lemonade's FLM probe failed on a missing `libxrt_coreutil.so.2`.
  - `backend_versions.json` pinned an FLM too old for some models.
  - No tok/s were reported.

  — [lemonade #1315](https://github.com/lemonade-sdk/lemonade/issues/1315)

### Inferences
- **NPU as the main model:** not worth it. FLM's Qwen4 decode (about 15 t/s on a Strix Halo; Strix Point should be similar or lower) is below balaur's iGPU 22–25 t/s with MTP. It would be a different, non-abliterated quant without balaur's engram. Its 22.2 GB pinned copy cannot coexist with llama-server's roughly 52 GB footprint in 54 GiB of RAM. Swapping llama-server out for it would lose decode speed.
- **NPU prefill for this model:** FLM's NPU prefill (903–1,180 t/s on Halo) is about 3× balaur's iGPU 340 t/s. This is the one place the NPU really beats the 890M on a 35B-A3B.
  - The Halo numbers may not transfer. Halo and Point have the same XDNA2 NPU class, but Halo has about 2× the memory bandwidth, and prefill is mostly compute-bound, so the gap should be smaller than the bandwidth ratio. No Strix Point number exists.
  - Nothing can hand an FLM prefill's KV cache to llama.cpp, so the gain cannot be used without replacing the whole serving stack.
- **NPU draft model for speculative decoding:** not feasible with llama.cpp. Drafts must run in-process, with a shared vocabulary, through a ggml backend. FLM is a separate server. balaur already uses MTP, which is a cheaper draft. FLM's own DFlash2 speculative Qwen4 is the in-NPU equivalent.
- **Side model concurrently:** the realistic use is FLM `whisper` / `cohere-transcribe2` speech-to-text, an embedding model or a small 1–4B assistant on the NPU.
  - This leaves the 890M's compute free and costs about 2 W.
  - It still draws LPDDR5X bandwidth. At FLM's measured effective about 22 GB/s, a busy NPU model could take a noticeable slice of the iGPU's bandwidth during decode. Light, bursty jobs (embeddings, transcription) matter less.
  - RAM is the binding limit: about 13 GiB available today.

### Gaps
- No Strix Point (HX 370) Linux numbers for `qwen4:35b-a3b` on FLM, and no Strix Point Linux figures for whisper or embeddings.
- No published measurement of NPU+iGPU contention: how much an active NPU model slows llama.cpp Vulkan decode on a shared bus. FLM #636 lists hybrid only as future work.
- Power numbers are vendor ratios only. No independent watt measurements were found.
- FLM's license terms for commercial or redistributed use were not confirmed.

## Q4: Installing on Fedora 45: packages, COPR, kernel/firmware needs, work and risk

### Takeaway
balaur already meets the kernel and firmware requirements: in-tree `amdxdna` in 7.3, firmware 1.1.2.64 (≥ 1.1.0.0 needed). Only userspace is missing.
- **XRT 2.25.0 has passed Fedora package review and is built for rawhide (fc46) and EPEL10, but there is no f45 branch.** The F45 repos have no XRT.
- FLM and the amdxdna XRT plugin are not in Fedora at all. They come from COPRs (abn/amd-npu, stsoe/xrt) or source builds.
- lemonade-server is in F45.

Today's path therefore needs a third-party COPR or a source build of XRT and FLM, plus a memlock change. That is moderate work. Waiting for Fedora 46 (or an f45 branch request) removes the XRT part.

### Cited Findings
**Requirements**
- FLM's Linux requirements are kernel 7.0+ with `amdxdna` (or `amdxdna-dkms`), NPU firmware ≥ 1.1.0.0, XRT and a memlock limit high enough ("unlimited").
- Distro packages: Ubuntu uses PPA `libxrt-npu2` + `amdxdna-dkms`. Arch uses `xrt` (2.25.0) + `xrt-plugin-amdxdna` (built from 2.21.75; the page flags the version mismatch). The source build fetches XRT v2.21.75. Fedora is not mentioned.

  — [FLM install_lin.md](https://github.com/ROCm/FastFlowLM/blob/main/docs/docs/install_lin.md)
- Lemonade's guide asks for linux-firmware ≥ 20260221 and says "Make sure `amd_iommu=off` is not part of your kernel command line" — [Lemonade FLM Linux guide](https://lemonade-server.ai/flm_npu_linux.html)

**Fedora packaging**
- Fedora package review for `xrt` (RHBZ 2480195): opened 2026-05-20 at 2.21.75, updated to 2.25.0 on 2026-08-30. The dist-git repo was created 2026-09-21 — [RHBZ 2480195](https://bugzilla.redhat.com/show_bug.cgi?id=2480195)
- Local checks via the Pagure and Bodhi APIs:
  - `src.fedoraproject.org/rpms/xrt` has branches `rawhide`, `main` and `epel10`, with no f45.
  - Bodhi shows `xrt-2.25.0-2.fc46` stable 2026-10-21 and `xrt-2.25.0-2.el10_4` stable 2026-11-03.
  - The rawhide spec builds with `-DXRT_NPU=1` and bundles xdna-driver shim sources.
  - No Fedora dist-git exists for `xrt-plugin-amdxdna`, `fastflowlm` or `xdna-driver` (all 404).

  — [Fedora xrt dist-git](https://src.fedoraproject.org/rpms/xrt), [Bodhi xrt](https://bodhi.fedoraproject.org/updates/?packages=xrt)
- COPR `abn/amd-npu` carries xrt-base, xrt-npu, xrt-devel, xrt-plugin-amdxdna and FastFlowLM for Fedora 44, 45 and rawhide, "as-is". Its plugin pins `xrt-base >= 2.26, < 2.27`, per a Fedora 44 guide. Older COPRs are xanderlent/amd-npu-driver (XRT 2.19, too old for FLM) and darrencocco/ryzen-ai-npu — [COPR abn/amd-npu](https://copr.fedorainfracloud.org/coprs/abn/amd-npu) (page blocked by Anubis; via search snippet), [routhjim gist](https://gist.github.com/routhjim/7b97886d85d7104775ea72b64186a934), [dev.to F43 guide](https://dev.to/ankk98/guide-to-setting-up-amd-ryzen-ai-npu-drivers-on-fedora-43-477i)
- abn (a Lemonade collaborator, Jun 2026) says the XRT userspace and FLM are on COPR `abn/amd-npu` and that recent kernels have the drivers in-tree. A Fedora 44 guide (Jul 2026) hit cmake 4 policy errors when building — [lemonade #1315](https://github.com/lemonade-sdk/lemonade/issues/1315)
- Fedora Discussion (F44, May–Jun 2026): users built XRT RPMs from AMD source by hand. Some COPRs were "out of sync". Fedora pointed people to the AI/ML SIG — [Fedora Discussion](https://discussion.fedoraproject.org/t/f44-amd-xdna-and-fastflowlm/192556)

### Inferences
- **Minimum moving parts for a side model today:**
  1. XRT and the amdxdna plugin from a COPR (one third party, unpinned), or a pinned source build of XRT 2.25/2.26 + xdna-driver in `install.sh`. A large C++ build with many deps, and `glibc-static` per #1315.
  2. FLM, from a COPR or a pinned build from `ROCm/FastFlowLM`.
  3. A memlock drop-in (`LimitMEMLOCK=infinity` on the service).
  4. `lemonade-server` from Fedora, or `flm serve` alone (fewer parts).
- **Risk:** low for the kernel, since no DKMS is needed. Moderate for userspace churn: XRT and plugin version pins mismatch across distros, and FLM ships weekly with breaking changes (e.g. 1.0.10 usage semantics, 1.0.13 CORS).
- None of this touches llama-server.
- **Pareto option:** wait for Fedora 46 (XRT in the distro), or ask for an f45 branch of `xrt`. Then only FLM remains outside Fedora.

### Gaps
- I could not confirm whether Fedora's `xrt` package includes the amdxdna shim plugin, or whether a separate `xrt-plugin-amdxdna` package is still needed. The spec bundles xdna shim sources and sets `XRT_NPU=1`, which suggests it might.
- The exact package versions in COPR abn/amd-npu for F45 are unknown; the page was blocked to the fetcher.
- I could not verify that Fedora's lemonade-server 11.5.2 can auto-install a portable FLM on Fedora, as it does on Ubuntu 26.04 ([abn/flm-portable](https://github.com/abn/flm-portable) exists).

## Q5: Memory-bandwidth reality: added throughput, or just power and iGPU relief?

### Takeaway
The NPU adds compute, not bandwidth. For bandwidth-bound decode on a shared LPDDR5X bus it cannot add throughput to the iGPU's model. In practice its decode path also reaches only a fraction of DRAM bandwidth, about 22 GB/s measured. Its value is compute-bound work: prefill of dense models, encoders, whisper. That work runs at about 2 W, freeing the 890M's compute and keeping heat down.

### Cited Findings
- Independent analysis: decode effective bandwidth is about 21.93 GB/s on Strix Point (FLM 0.9.45). "Theoretical XDNA2 compute (about 50 TOPS INT8) is not the limiting factor in observed decode"; fusion and data movement dominate. No concurrent NPU+GPU measurements exist — [FLM #636](https://github.com/ROCm/FastFlowLM/issues/636)
- The llama.cpp #21725 author: decode is memory-bound on these NPUs. The suggested remedies are speculative decoding and fused kernels — [llama.cpp #21725](https://github.com/ggml-org/llama.cpp/issues/21725)
- NPU prefill beats Vulkan only for dense models (Qwen3.5-9B: 335 vs 189 t/s on a Ryzen AI 7 PRO 350). For 35B-A3B MoE it loses (182 vs 244) — [llama.cpp #21725](https://github.com/ggml-org/llama.cpp/issues/21725)
- FLM's own full-NPU MoE implementation reaches 903–1,180 t/s prefill on Qwen4-35B-A3B (Strix Halo). Fused expert kernels do make the NPU fast at MoE prefill when the runtime owns the whole model — [FLM Qwen4 results](https://fastflowlm.com/docs/benchmarks/qwen4_results/)
- Zest: splitting work between NPU and GPU was slower on Strix Point, so the split is off by default there — [zest README](https://github.com/Cyronius/ggml-xdna)

### Inferences
- On balaur, decode (about 22–25 t/s) is bandwidth-bound on the iGPU. Anything on the NPU that streams weights will slow it a little, not speed it up.
- The NPU is a "free compute, shared bus" device: good for bursty side jobs, bad for anything that would run during decode at length.
- **The best NPU win for balaur's main model would be a prefill offload for MoE**, and that exists only inside FLM.

### Gaps
- No measurement anywhere of llama.cpp Vulkan decode slowdown while the NPU runs a concurrent model on Strix Point.
- No measured NPU DMA bandwidth ceiling for XDNA2 from AMD.
