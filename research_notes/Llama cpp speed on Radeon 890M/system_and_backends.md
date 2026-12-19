# System-level and backend levers for llama.cpp on Ryzen AI 9 HX 370 / Radeon 890M (gfx1150), Dec 2026

## Current state of this machine (read-only inspection, 2026-12-19, while llama-server was generating)

Observed locally (no web source; commands were `cat` on sysfs/procfs, `rpm -q`, `dnf list --available`, `modinfo -p`):
- Kernel 7.3.9-300.fc45, mesa-vulkan-drivers 26.3.2, linux-firmware 20261124. Cmdline has no IOMMU, amdgpu or hugepage options (`rhgb quiet` only).
- Modprobe: `options ttm pages_limit=12058624` (46 GiB) and `options amdgpu dcdebugmask=0x800`. ttm `page_pool_size` = 0 (default), `dma32_pages_limit` = 524288. `amdgpu.gttsize` is -1 (auto) per modinfo.
- amdgpu: VRAM carve-out 8192 MiB, BAR 8192 MiB; GTT total 49.4 GB, GTT used about 33.7 GB, VRAM used about 8.56 GB (so the model sits mostly in GTT and the 8 GB carve-out is full).
- GPU under load: `gpu_busy_percent` 95, `power1_average` 34.5 W, sclk 2629 MHz (DPM levels 600/2629/2900, OD range 600–2900), temperature 61–62 °C, k10temp 62 °C. `power_dpm_force_performance_level` = `auto`. There is **no `pp_power_profile_mode` file** on this APU, so the COMPUTE power profile knob does not exist here.
- `pp_dpm_mclk` top level is 1000 MHz (current), `pp_dpm_fclk` 400–1960 MHz (current 1200 MHz while sampled).
- CPU: amd-pstate-epp in `active` mode, governor `powersave`, EPP `balance_performance`.
- No ACPI platform profile is exposed (`/sys/firmware/acpi/platform_profile` missing, `/sys/class/platform-profile/` empty). power-profiles-daemon, tuned, tuned-ppd are not installed (all are in the Fedora 45 repos). `ryzenadj` is not in the Fedora repos.
- IOMMU is on (AMD-Vi). The iGPU 0000:66:00.0 is already in an **`identity`** IOMMU domain (passthrough); other devices use DMA-FQ.
- THP: `enabled` = madvise, `defrag` = madvise, shmem_enabled = never; AnonHugePages only 4 MB; no hugetlbfs pages reserved.
- NPU: `amdxdna` loaded, `/dev/accel/accel0` present, firmware 1.1.2.64 (meets FastFlowLM/Lemonade minimum 1.1.0.0). XRT is not installed and not found in Fedora repos.
- Fedora 45 repos offer `rocm` 7.2.0-7, `rocm-hip` 7.2.2-4 and `llama-cpp` b9840-2 (older than the local b13418).
- llama-server args: `--load-mode mmap --lazy-mode on -ot per_layer_token_embd=CPU --spec-type draft-mtp --spec-draft-n-max 2 --ctx-size 262144` (MTP speculative decoding is already on).
- `dmidecode` is not installed, so the memory speed could not be read directly (see the bandwidth section for an inference from `pp_dpm_mclk`).

## Power/TDP: is the machine power-limited, and what knobs exist?

### Takeaway
The power profile is the biggest documented system lever on Strix Point. One HX 370 owner measured +36% tg and +120% pp going from power-saver to performance on AC. This box exposes no ACPI platform profile, so the sustained limit is whatever the BIOS sets. The 890M sat at about 34 W and 2629 of 2900 MHz under load at 62 °C, which suggests it is power-limited rather than thermally limited. The BIOS TDP/power mode setting is the main thing to check. ryzenadj (not in Fedora) is the only runtime override, and it is unsupported.

### Cited Findings
- On a Framework 13 with HX 370 and 890M (DDR5-5600), Vulkan llama-bench Qwen3-8B Q4_K_M: power-saver gave pp512 146 / tg128 9.87 t/s, and performance (AC) gave pp512 322 / tg128 13.41 t/s. gpt-oss-20B MXFP4 went from 234/17.44 to 390/23.43 t/s. The author measured bandwidth use rising from about 49.6 GB/s (55%) to 67.4 GB/s (75%) — [msf blog, Framework 13 Strix Point](https://msf.github.io/blogpost/local-llm-performance-framework13.html)
- The same author only *projected* (did not measure) about +3–5% pp from `tuned accelerator-performance` and about +1–2% from `amd_iommu=off` — [msf blog](https://msf.github.io/blogpost/local-llm-performance-framework13.html)
- Vendors can configure Strix Point anywhere from 15 W to 54 W. RyzenAdj v0.17.0 added Strix Point PM-table support (0x005D0009). One HX 370 `ryzenadj --info` showed STAPM 25 W and PPT 30 W. On a Framework 16 the EC overrode ryzenadj's STAPM under the performance profile — [search summary of Framework community / FlyGoat RyzenAdj](https://github.com/FlyGoat/RyzenAdj); [FW16 and SPL/STAPM](https://community.frame.work/t/fw16-and-spl-stapm/69781)
- A Linux AMD DPTCi driver for runtime APU power/thermal tuning has been posted, and its SoC table includes the HX 370 (handheld-oriented, not necessarily merged) — [Phoronix](https://phoronix.com/news/amd-dptci-linux-driver)
- Locally: no `pp_power_profile_mode` and no platform_profile. GPU at 34.5 W, sclk 2629/2900 MHz, 62 °C (see the state section).

### Inferences
- With no platform_profile, power-profiles-daemon/tuned-ppd can only change CPU EPP, not the SoC power limit. For a GPU-bound decode, gains from installing them are likely small (CPU EPP affects the CPU-side engram lookups and the host thread). The large power-saver to performance jump in the Framework data comes from firmware platform profiles that this box does not expose.
- The quickest test of whether more power helps is the BIOS "performance/TDP" setting, if the mini PC has one (many mini PCs offer 35/45/54 W modes). Decode is bandwidth-bound, so a higher GPU clock mainly helps prompt processing. tg could still gain if fclk/memory clocks are held down at the lower power state. In the Framework data, tg gained 36% and bandwidth use rose from 55% to 75%.
- Forcing `power_dpm_force_performance_level=high` pins sclk/fclk at max. Its effect on a power-capped APU is unverified and it raises idle power. It is a sysfs write (testable, but not done here).
- ryzenadj would have to be built and pinned from `install.sh` (not in Fedora), needs root and raw SMU access, and is overridden by some ECs. It is a risky, low-priority lever compared with the BIOS setting.

### Gaps
- The actual STAPM/PPT limits on this box are unknown: they need `ryzenadj --info` (not installed) or a parsed `gpu_metrics` (binary, not decoded here).
- I found no measurement of `power_dpm_force_performance_level=high` on 890M LLM throughput.

## Memory: carve-out vs GTT, IOMMU, THP/hugepages, mmap/mlock

### Takeaway
On a UMA APU a bigger BIOS carve-out does not make memory faster. AMD recommends a *small* carve-out (0.5 GB) plus a raised TTM limit, which this box already does via ttm.conf. The one real memory-path win in sight is **Linux 7.4's AMD IOMMU "PerfOpt"**: Phoronix measured up to 18–23% higher llama.cpp throughput, explicitly including Strix Point and the 890M. It is enabled by default for iGPUs. 7.4 was at rc7 on 2026-12-13, so it arrives with a normal Fedora kernel update. `amd_iommu=off` is the older, cruder version of this: about 2% tg on Strix Halo, and it breaks the NPU.

### Cited Findings
- AMD ROCm docs for RDNA3.5 APUs (gfx1150/1151/1152): "keep the dedicated VRAM reservation in BIOS small (for example, 0.5 GB)". There is no speed difference between carve-out and GTT because memory is physically shared. Raise the TTM limit (`/sys/module/ttm/parameters/pages_limit`, in pages, e.g. via `amd-ttm --set <GB>`, which writes `/etc/modprobe.d/ttm.conf`). Default GTT is about 50% of RAM. The doc does not mention `gttsize` — [AMD ROCm RDNA3.5 system optimization](https://rocm.docs.amd.com/en/latest/how-to/system-optimization/strixhalo.html)
- The same page lists minimum kernels for gfx1151 (6.18.4 on other distros) and says ROCm 10.0/10.1, 7.14.x and 7.2.1–7.2.4 are stable on fixed kernels — [AMD ROCm docs](https://rocm.docs.amd.com/en/latest/how-to/system-optimization/strixhalo.html)
- Linux 7.4 adds AMD IOMMU "PerfOpt" (part of the AMD IOMMU spec): it lets the iGPU bypass the IOMMU when accessing system memory. amdgpu enables it by default on iGPUs, and it can be forced off with `amdgpu.iommu_perfopt=0`. Phoronix tested Strix Halo, Strix Point (Ryzen AI 9 365, LPDDR5-7500, Radeon 880M on a Zenbook S16) and Krackan, and found "gains as high as 23%" across Lemonade's ROCm and Vulkan llama.cpp back-ends, "PerfOpt on Strix Point with the Radeon 890M" included (article dated 29 Sep 2026) — [Phoronix: AMD Boosting AI/LLM Performance For Radeon iGPUs As Much As 18~23% With Linux 7.4](https://www.phoronix.com/review/amd-perfopt) and [page 3, Strix Point](https://www.phoronix.com/review/amd-perfopt/3)
- kernel.org on 2026-12-19: mainline 7.4-rc7 (2026-12-13), stable 7.3.9 — [kernel.org](https://www.kernel.org/)
- Strix Halo community: `amd_iommu=off` gave about 6% faster memory reads, but llama.cpp tg changed by about 2% or less. One user saw HIP crashes with IOMMU off, tried `amd_iommu=pt`, and reported about 5% slower llama.cpp — [search summary of Framework community "Llama.cpp/vLLM Toolboxes for LLM inference on Strix Halo"](https://community.frame.work/t/llama-cpp-vllm-toolboxes-for-llm-inference-on-strix-halo/74916) (individual posts not opened; treat as anecdotal)
- Lemonade's NPU guide: "Make sure `amd_iommu=off` is not part of your kernel command line" (the NPU needs the IOMMU) — [Lemonade FLM NPU Linux](https://lemonade-server.ai/flm_npu_linux.html)
- mmap vs no-mmap on HX 370 Vulkan: tg128 11.44 ± 0.47 vs 11.26 ± 0.22, within noise — [msf blog](https://msf.github.io/blogpost/local-llm-performance-framework13.html)
- Locally: the GPU is already in an `identity` IOMMU domain, so `iommu=pt` changes nothing for it. THP is `madvise` and hugetlbfs is unused.

### Inferences
- Shrinking the BIOS carve-out from 8 GB to 0.5–2 GB would not speed up inference. It would give about 6–7 GB back to the OS/page cache, which matters here because the 21.8 GB engram table is mmapped. That is a capacity and robustness gain, not a speed gain. Keep the TTM limit as is, or raise it to match.
- The 7.4 kernel (PerfOpt) is likely the largest "free" win: +up to about 20% on Strix Point per Phoronix. It needs no config and keeps the NPU usable, unlike `amd_iommu=off`. It should land in Fedora 45 updates a few weeks after 7.4 final (expected late Dec 2026). Fedora usually ships a new major kernel to stable releases after a couple of point releases (from general Fedora practice, not verified for 7.4). Compare before and after with `llama-bench` and with `amdgpu.iommu_perfopt=0`.
- `amd_iommu=off` on 7.3 as a stopgap: small, uncertain gain (≤2% tg on Strix Halo), it disables the NPU, and it removes DMA protection. Not worth it.
- Hugepages/THP for the CPU-resident engram table: it is read sparsely (one row per token per layer), so TLB pressure is small. No source shows a gain. mlock (`--mlock`) only stops it being paged out under memory pressure. That is useful for latency stability if page cache gets evicted, but costs 21.8 GB of pinned RAM. ttm `page_pool_size` tuning has no documented LLM effect.

### Gaps
- I found no 890M-specific numbers for PerfOpt, only Phoronix's headline "as high as 23%" and the Strix Point page (charts not readable in text). Whether the gain is in tg, pp or both on the 890M is unclear.
- I found no source testing THP/hugetlbfs for llama.cpp on APUs.

## Theoretical ceiling: bandwidth and tok/s headroom

### Takeaway
HX 370 LPDDR5X is 7500 or 8000 MT/s on a 128-bit bus: 120–128 GB/s theoretical, about 96 GB/s measured from the 890M via Vulkan at 7500. For a ~3B-active MoE at ~7 bits/weight (about 2.6–3 GB read per token), the bandwidth ceiling is roughly 30–40 tok/s of *non-speculative* decode. The current 22–25 tok/s (with MTP drafting) is therefore around 60–80% of that ceiling. System tuning can add perhaps 10–25%, not 2×.

### Cited Findings
- Chips and Cheese measured 96.11 GB/s from the Radeon 890M via Vulkan on LPDDR5X-7500 (120 GB/s theoretical) — [Chips and Cheese: AMD's Radeon 890M](https://old.chipsandcheese.com/2024/08/24/amds-radeon-890m-strix-points-bigger-igpu/)
- AMD later raised the Strix Point spec to LPDDR5X-8000 (128 GB/s); the date of the change is unknown — [Notebookcheck](https://www.notebookcheck.net/AMD-Ryzen-AI-300-Strix-Point-CPUs-get-marginal-RAM-speed-upgrade.913703.0.html); [Tom's Hardware](https://www.tomshardware.com/pc-components/cpus/amd-silently-bumped-up-memory-specifications-for-ryzen-ai-300-cpus-strix-point-now-supports-lpddr5x-8000-as-opposed-to-lpddr5x-7500)
- On the DDR5-5600 Framework 13, the 890M reached 75% of theoretical bandwidth on the performance profile. The author put a "realistic" ceiling at 85% — [msf blog](https://msf.github.io/blogpost/local-llm-performance-framework13.html)

### Inferences
- Memory speed of this box: `pp_dpm_mclk` tops out at 1000 MHz. LPDDR5X transfers 8 bits per CK cycle, so this is consistent with **LPDDR5X-8000** (128 GB/s theoretical). It is an inference; a 7500 kit would show about 937 MHz. Confirm with `dmidecode -t memory` (package not installed).
- Bytes per token: 30.5 GB on GPU for ~35B params is about 0.87 B/param. With about 3B active params per token that is about 2.6 GB/token, plus attention/KV reads that grow with context. At 96–105 GB/s achievable: about 37–40 tok/s at zero context, lower at long context. The per-token engram lookups on CPU are tiny (single rows) and not bandwidth-relevant. MTP drafting (n-max 2) can push the observed rate above the plain-decode ceiling when acceptance is high, so the 22–25 figure is not directly comparable. Measure plain tg with `llama-bench` for a clean ratio.
- Prompt processing (340 t/s) is compute-bound (16 CUs at ≤2.9 GHz), so power limit and backend (ROCm/rocWMMA, coopmat) matter more there than bandwidth.

### Gaps
- No measured 8000 MT/s 890M bandwidth figure was found.
- The exact active-parameter count and quant mix for "Qwen4-35B-A3B UD-Q6_K_XL" were not verified. The figures above are estimates from the file size.

## Backend alternatives on gfx1150: ROCm/HIP, NPU, CPU

### Takeaway
Stay on Vulkan/RADV for decode. On Strix Point, Vulkan beat ROCm about 2× on tg in a direct HX 370 test, and Phoronix's Oct 2026 tests still found Vulkan faster in throughput on RDNA3.5/RDNA4 (ROCm had lower time-to-first-token). ROCm is now in Fedora 45 (rocm 7.2.x, gfx1150 listed), so a HIP build is feasible for *prompt processing*. A split "HIP for pp, Vulkan for tg" is not possible in one server, though. The XDNA2 NPU works on Linux via FastFlowLM/Lemonade (firmware here is OK), but it runs its own small model catalogue, not llama.cpp GGUFs. It is not a practical prefill accelerator for this 35B MoE.

### Cited Findings
- HX 370 / 890M, Qwen3-8B, power-saver: Vulkan pp512 146 / tg128 9.87, ROCm (HIP) 207 / 4.76, CPU (24 threads) 132 / 2.59. ROCm wins pp, Vulkan wins tg by about 2× — [msf blog](https://msf.github.io/blogpost/local-llm-performance-framework13.html)
- Phoronix (5 Oct 2026, Lemonade + llama.cpp on Strix Halo and R9700): Vulkan "was delivering more tokens per second while the ROCm back-end enjoyed lower latency" (time to first token) — [Phoronix: ROCm vs Vulkan for Lemonade](https://www.phoronix.com/review/lemonade-vulkan-rocm/3)
- Phoronix ROCm 7.0 on Strix Halo: Vulkan fastest on Qwen3-8B and gpt-oss-20b, with a large pp advantage on gpt-oss-20b — [Phoronix ROCm 7 Strix Halo](https://www.phoronix.com/review/amd-rocm-7-strix-halo/3)
- Conflicting Strix Halo note: ROCm 2.3× Vulkan tg at empty context (46 vs 32), narrowing to 1.3× at full context, with Vulkan more stable (ROCm 7.13, llama.cpp b9188) — [Level1Techs Strix Halo notes](https://forum.level1techs.com/t/strix-halo-llm-inference-notes/249466/9)
- AMD's ROCm 7.1 Radeon/Ryzen Linux matrix lists gfx1150, and ROCm 7.2.0 added rocWMMA support for gfx1150 — [AMD Radeon/Ryzen Linux support matrix](https://rocm.docs.amd.com/projects/radeon-ryzen/en/docs-7.1/docs/compatibility/compatibilityryz/native_linux/native_linux_compatibility.html); [ROCm 7.2.0 release notes](https://rocm.docs.amd.com/en/docs-7.2.0/about/release-notes.html)
- The Fedora HC SIG lists gfx1150 among supported targets, with install via `sudo dnf install rocm` — [Fedora SIGs/HC](https://fedoraproject.org/wiki/SIGs/HC). The Fedora ROCm 8.x change proposal for F45 does not list gfx1150 among *new* additions — [Fedora Changes/ROCm_8.x](https://fedoraproject.org/wiki/Changes/ROCm_8.x). Locally, F45 repos have rocm 7.2.0-7 and rocm-hip 7.2.2-4.
- FastFlowLM/Lemonade NPU on Linux: needs XDNA2 (Strix Point supported), kernel 7.0+ in-tree amdxdna, NPU firmware ≥1.1.0.0, a high memlock limit, and IOMMU on. The guides cover Ubuntu/Debian/Arch; other distros must build XRT + the xdna plugin from source. Fedora is not mentioned — [Lemonade FLM NPU Linux](https://lemonade-server.ai/flm_npu_linux.html)
- FastFlowLM is MIT-licensed including the NPU kernels. Linux support was added 2026-03-11. It runs its own model catalogue (named examples are 1–4B models such as llama3.2:1b and Qwen3-4B), not llama.cpp — [FastFlowLM README](https://raw.githubusercontent.com/FastFlowLM/FastFlowLM/main/README.md)
- Anecdotal Strix Halo NPU run with the smallest model: about 83.6 tok/s prefill and 39.5 tok/s decode — [sleepingrobots: Lemonade NPU on Strix Halo](https://sleepingrobots.com/dreams/lemonade-server-npu-strix-halo/) (via search summary)
- Flash-attention shader changes in llama.cpp Vulkan gave +6% to +19% pp on RDNA2/3/APUs (not gfx1150-specific); a Mesa 25.3 RADV update gave about +13% pp512 in another test — [Level1Techs Vulkan shader tuning](https://forum.level1techs.com/t/profiling-and-tuning-llama-cpp-whisper-cpp-vulkan-shaders-on-amd-rdna-2-3-intel-arc-and-apus/261952); [Hardware Corner](https://www.hardware-corner.net/llama-cpp-amd-radv-vulkan-driver-update/)

### Inferences
- A HIP build is worth one A/B benchmark at most, aimed at pp. It adds a large stack (ROCm about several GB of packages), and the HX 370 data says tg roughly halves. That conflicts with the "few moving parts" principle for an uncertain gain. If tried, use Fedora's `rocm-hip`/`hipblas` packages and a `-DGGML_HIP=ON -DAMDGPU_TARGETS=gfx1150` build (optionally `-DGGML_HIP_ROCWMMA_FATTN=ON`) alongside the Vulkan binary, and switch back by default.
- The NPU is not a lever for this model: there is no llama.cpp NPU backend, no Fedora XRT package, and the model catalogue is small. Its only realistic role would be a separate small model (e.g. a 1–4B helper) that frees the iGPU, which is out of scope here.
- CPU-only/ZenDNN is irrelevant for the GPU-resident part. The CPU already serves the engram table.

### Gaps
- I found no gfx1150 ROCm-vs-Vulkan benchmark on ROCm 7.2.x/10.x with a MoE model. The HX 370 data is Qwen3-8B dense and does not state the ROCm version.
- Whether llama.cpp Vulkan uses KHR_cooperative_matrix on gfx1150 with Mesa 26.3 could not be confirmed. It can be checked in the llama-server startup log line ("matrix cores: KHR_coopmat").

## Kernel/Mesa versions: regressions or improvements for gfx1150, late 2026

### Takeaway
The notable upcoming improvement is Linux 7.4 PerfOpt (above). I found no reported RADV or amdgpu regression for gfx1150 LLM workloads in late 2026. Mesa 26.x has been adding RDNA3/3.5 optimizations, mostly graphics-oriented.

### Cited Findings
- Linux 7.4: AMD IOMMU PerfOpt for iGPUs, up to 18–23% llama.cpp gains on Strix Halo/Point/Krackan; 7.4 final expected around the end of 2026, and a likely LTS — [Phoronix amd-perfopt](https://www.phoronix.com/review/amd-perfopt)
- Mesa 26.0 merged RDNA3/RDNA3.5 fast-clear/comp-to-single optimizations, with an unspecified benefit, graphics-focused — [Phoronix RADV Mesa 26.0](https://phoronix.com/news/radv-more-perf-mesa-26.0)
- RADV cooperative-matrix support "now works with good perf" (XDC 2025 talk, not gfx1150-specific) — [XDC 2025 RADV slides](https://indico.freedesktop.org/event/10/contributions/428/attachments/263/351/xdc2025_radv_are_we_there_yet.pdf)

### Inferences
- Keep kernel and Mesa current via normal Fedora updates. 7.4 is the one to watch for and benchmark. The local llama.cpp (b13418) is far newer than Fedora's packaged llama-cpp (b9840), so keep the pinned upstream build. Shader improvements in the Vulkan backend (FA, MoE matmul-id) arrive through llama.cpp version bumps, not system changes.

### Gaps
- I found no late-2026 changelog entries specific to gfx1150 compute in Mesa 26.1–26.3, and no regression reports; this is absence of evidence only.
