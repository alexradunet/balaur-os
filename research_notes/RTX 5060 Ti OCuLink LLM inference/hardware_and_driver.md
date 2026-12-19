# RTX 5060 Ti 16 GB over OCuLink on a Strix Point mini PC (Fedora 45): hardware path and NVIDIA driver setup

Researched 2026-12-19. Local facts were read directly from the machine (marked "local check"); everything else is cited.

**Local check, which changes the premise of the brief:** the host is a **GMKtec NucBox EVO-X1** (DMI `sys_vendor=GMKtec`, `product_name=NucBox EVO-X1`, BIOS `EVO-X1 1.03`, dated 2025-02-18). The EVO-X1 has a **native front-panel OCuLink port**, so no M.2-to-OCuLink adapter is needed. Also from local checks:
- Both NVMe root ports (00:02.1 and 00:03.2) and both SSDs are at `LnkSta: Speed 16GT/s, Width x4` (Gen4 x4), with ASPM L1 enabled.
- Root is on `nvme0n1` (Kingston NV3, bus 65:00.0, behind root port 00:03.2). `nvme1n1` (Crucial P3, 61:00.0, behind 00:02.1) holds two unmounted partitions.
- No extra root port shows up for the OCuLink port while it is empty. Root port 00:01.1 reserves bus range [01-60] with nothing behind it, which looks like the USB4 tunnel hot-plug window.
- Secure Boot is **disabled**. Kernel is 7.3.9-300.fc45 and GCC is 16.2.1.
- Enabled repos are fedora, updates and openh264 only. **RPM Fusion is not enabled yet.**

## 1. OCuLink link vs USB4, docks, cables, PSU sequencing, hot-plug

### Takeaway
Use the EVO-X1's own OCuLink port (PCIe 4.0 x4, about 64 Gbit/s) with a dock that has redrivers, or one that is known to work, plus the short cable that comes with it. Signal integrity is the main source of failures with RTX 5060 Ti OCuLink setups on Linux, more than drivers. When the link is flaky, the usual fixes are a shorter or better cable, a redriver, and forcing a lower PCIe generation. Turn the dock and GPU on before the host, and don't hot-plug.

### Cited Findings
- The GMKtec EVO-X1 (Ryzen AI 9 HX 370) has an OCuLink port for eGPUs at PCIe 4.0 x4 (about 64 Gbps), and it is not hot-swappable. Sources disagree on where the port sits on the case. — [Notebookcheck (2024-11-12)](https://www.notebookcheck.net/EVO-X1-GMKtec-confirms-new-details-for-powerful-new-mini-PC-with-OCuLink-and-USB4-ports.916794.0.html); [Tom's Hardware](https://www.tomshardware.com/desktops/mini-pcs/gmk-shows-off-ryzen-ai-9-hx-370-powered-evo-x1-mini-pc-with-oculink-port-for-gpu-hints-at-future-ryzen-ai-max-395-version); [TweakTown](https://www.tweaktown.com/news/101193/gmktech-evo-x1-mini-pc-features-amd-ryzen-ai-hx-370-strix-point-apu-oculink-connectivity/index.html); [TechRadar review](https://www.techradar.com/computing/gmktec-evo-x1-ai-mini-pc-review) (launch coverage from 2024; the port spec has not changed)
- OCuLink beats Thunderbolt 5 on bandwidth and latency. In one test with an RTX 5070 Ti, TB5 trailed a native connection by 19–25%. — [Yahoo/Tom's Hardware-sourced](https://tech.yahoo.com/computing/articles/oculink-outpaces-thunderbolt-5-nvidia-182957392.html)
- A Ryzen AI 9 HX 370 mini PC (Minisforum AI X1 Pro) with a Minisforum DEG1 dock and an RTX 5060 Ti nearly matched a 9800X3D desktop in Cyberpunk 2077 at 1440p (about 53 vs 53 FPS). The article does not say whether the link was OCuLink. This is a gaming test, not inference. — [Tom's Guide](https://www.tomsguide.com/gaming/pc-gaming/i-shrunk-my-gaming-setup-to-a-mini-pc-and-egpu-its-shockingly-good-and-cheaper-too)
- **The closest failure case: an RTX 5060 Ti on Linux through an ADT-Link F9G (passive NVMe-to-OCuLink).** The host was a Ryzen 9 7945HX on Debian Trixie, kernel 6.14, with open driver 575.57.08. It hit "GSP timeout" crashes that needed a cold reboot, plus Ollama hangs and CUDA error 719. `nvidia-smi pci -gErrCnt` showed `L0_TO_RECOVERY_COUNTER` climbing (56, then 81, then 164), and the link kept dropping to 2.5 GT/s or x1. An NVIDIA forum moderator blamed the F9G's lack of redrivers and recommended a dock with redrivers (Minisforum DEG1, EXP-GDC OCuP4v2) or the ADT-F4Q redriver M.2 adapter. Forcing Gen1 made it stable enough for small models. A DEG1 with its bundled cable trained at 16 GT/s x4 but still fell back to 2.5 GT/s. Moving the GPU into a real x16 slot fixed everything, so the fault was in the eGPU path, not the GPU or driver. (June 2025) — [NVIDIA forums "Crashing eGPU"](https://forums.developer.nvidia.com/t/crashing-egpu/336319)
- A second RTX 5060 Ti OCuLink failure: a Minisforum MS-01 (Intel) on Proxmox kernel 6.8 with open drivers 570.153.02, 575.51.02 and 575.51.03. The GPU was visible for 10–30 s, then `_kgspRpcRecvPoll` GSP RPC timeouts, then "No devices were found". `NVreg_EnableGpuFirmware=0` did not help (Blackwell cannot run without GSP firmware). Unresolved. (May 2025, old kernel and driver.) — [NVIDIA forums](https://forums.developer.nvidia.com/t/rtx-5060-ti-oculink-gsp-firmware-crash-on-575-51-02-with-linux-6-8-12/333962)
- Jeff Geerling: "Not all OCuLink eGPU docks are created equal". The Minisforum DEG1 failed to detect an RX 7900 XT until the cable was swapped, and with some cards it needed a ReDriver M.2-to-OCuLink adapter (Micro SATA brand). "Not all OCuLink cables are created equal". Most M.2-to-OCuLink adapters are passive pin-to-pin and degrade link quality. On the DEG1, the bottom DIP switch TGX=OFF was "the most important change". A reader reported llama-bench scores unchanged with the ReDriver adapter. The JMT OCuLink dock worked with every card he tried. (2025-09-29, updated Oct 2025) — [jeffgeerling.com](https://www.jeffgeerling.com/blog/2025/not-all-oculink-egpu-docks-are-created-equal/)
- ADT-Link F9G (v1.1) users report both success (GPU-Z showed PCIe 4.0 x4) and warnings that newer high-power GPUs may not work. — [Framework community thread](https://community.frame.work/t/it-exists-custom-oculink-adapter-for-the-dual-m-2-expansion-bay-module/78177?page=3)
- Vendor listings for M.2-to-OCuLink adapters say OCuLink does not support hot swapping. — [search results summary of Newegg listings](https://www.newegg.com/letlinkso-lls-cd-1pc4oc-01-pcie-to-oculink-adapter/p/17Z-0154-00009)
- Turnkey alternative: the MOREFINE G2 eGPU has a built-in desktop RTX 5060 Ti 16 GB with TB5 plus OCuLink (PCIe 4.0 x4). It was $1,099 at pre-order and shipped from late May 2026. No benchmarks were found. — [Wccftech](https://wccftech.com/morefine-launches-g2-egpu-with-rtx-5060-ti-16-gb-thunderbolt-5-oculink/); [Notebookcheck](https://www.notebookcheck.net/Compact-Nvidia-RTX-5060-Ti-16GB-eGPU-launches-with-Thunderbolt-5-and-OCuLink.1283205.0.html)

### Inferences
- With a native port, the parts that can fail are the dock and the cable. Prefer a dock with redrivers or a proven one (DEG1 with the TGX switch OFF, JMT, EXP-GDC OCuP4v2) and the shortest cable that came with it (about 50 cm or less).
- After install, check `lspci -vv` LnkSta and `nvidia-smi pci -gErrCnt` while under load. If `L0_TO_RECOVERY_COUNTER` keeps rising, or the link drops below 16GT/s x4, step down to Gen3. For LLM inference with the model fully in VRAM, Gen3 x4 (about 3.9 GB/s) costs very little. Only model load time and partial CPU offload care about link speed.
- Bandwidth for this use: once weights sit in 16 GB of VRAM, token generation hardly touches PCIe. The link matters for load time (a 10 GB GGUF loads in about 2 s at Gen4 x4, about 3 s at Gen3, and more like 4–5 s over USB4 at 2–3 GB/s effective) and for any layers or MoE experts left in system RAM.
- The OCuLink root port did not show in `lspci` while empty (local check). That fits a non-hot-plug port that only enumerates if the GPU is present and powered at POST. The practical rule: switch the dock and PSU on first, then boot the host. If the dock loses power while the host is running, expect the GPU to drop off the bus with Xid 79 ("fallen off the bus") and need a host reboot. A reboot, not a rescan, is the reliable fix.
- The EVO-X1 also has USB4. A TB/USB4 dock is a hot-pluggable fallback at roughly half the bandwidth, but OCuLink is clearly better here.

### Gaps
- I found no published build of an RTX 50-series card on the **EVO-X1's** own OCuLink port under Linux. Most EVO-X1 eGPU reviews used GMKtec's AD-GP1 (Radeon 7600M XT) on Windows.
- I could not confirm whether the EVO-X1's OCuLink port shares lanes with an M.2 slot. Both NVMe slots currently show Gen4 x4 (local check), which suggests the OCuLink port has its own lanes, but that is unverified.
- No source documents a PCIe-generation option in the EVO-X1 BIOS 1.03. Look under Advanced → AMD CBS → NBIO / PCIe, or set `pcie_port`-level speed with `setpci` on the root port as a fallback. This is unverified.

## 2. Strix Point specifics and BIOS settings

### Takeaway
There are no Strix Point–specific blockers in the sources. HX 370 mini PCs with RTX 5060 Ti eGPUs perform close to a desktop. Leave Above 4G decoding and Resizable BAR on, which is the default on modern AMD firmware. If the link is unstable, try turning PCIe ASPM off for the eGPU (`pcie_aspm=off`, or per device).

### Cited Findings
- A Minisforum AI X1 Pro (HX 370) with a DEG1 and RTX 5060 Ti performed close to a 9800X3D desktop (2026). — [Tom's Guide](https://www.tomsguide.com/gaming/pc-gaming/i-shrunk-my-gaming-setup-to-a-mini-pc-and-egpu-its-shockingly-good-and-cheaper-too)
- GMKtec followed up with the EVO-X1 Pro (Ryzen AI 9 HX 470), which keeps OCuLink (July 2026). — [TechPowerUp](https://www.techpowerup.com/351210/gmktec-launches-evo-x1-pro-mini-pc-with-ryzen-ai-9-hx-470-and-egpu-support-via-oculink); [Wccftech](https://wccftech.com/gmktec-powers-its-evo-x1-pro-mini-pc-with-ryzen-ai-9-hx-470-and-oculink-interface/)
- Local check: ASPM L1 is currently enabled on the NVMe root ports, so the firmware enables ASPM.

### Inferences
- Resizable BAR: a 5060 Ti has 16 GB VRAM. With ReBAR, BAR1 is 16 GB (check with `nvidia-smi -q -d MEMORY` → "BAR1 Memory Usage Total"). Without it, BAR1 is 256 MB, which is fine for CUDA inference. ReBAR is nice but not required for llama.cpp.
- Updating the EVO-X1 BIOS beyond 1.03 (Feb 2025) might bring AGESA fixes. Check GMKtec's support page; I did not verify whether a newer BIOS exists.

### Gaps
- I found no reports of Blackwell-specific problems on AMD hosts over OCuLink beyond the generic signal-integrity failures above. The two failure reports were on Intel MS-01 and AMD 7945HX hosts.

## 3. NVIDIA driver on Fedora 45: packages, open modules, CUDA, Secure Boot, headless

### Takeaway
Use **RPM Fusion nonfree**: `akmod-nvidia` 620.85.02 plus `xorg-x11-drv-nvidia-cuda` are already built for fc45. RPM Fusion now uses the **open kernel module by default**, which Blackwell requires. No tainted repo is needed. NVIDIA's own CUDA repo for **fedora45 holds only DCGM packages (as of 2026-11-26), with no driver or toolkit**. The latest CUDA (13.5) officially supports only Fedora 44. So to build llama.cpp with CUDA you need the toolkit from the fedora44 repo (or a container), with GCC 16 within nvcc's range. Secure Boot is off on this machine, so no MOK signing is needed.

### Cited Findings
- RPM Fusion: "The standard kmod-nvidia package ships both proprietary and prebuilt open variants, and the prebuilt open version is used by default." Building the open driver from full source (`akmod-nvidia-open`) lives in the **tainted** repo and is not recommended by default. The open kernel driver covers Turing and newer. The 595+ driver is the default on Fedora 44+. — [RPM Fusion Howto/NVIDIA](https://rpmfusion.org/Howto/NVIDIA)
- Older Fedora forum advice says RTX 50 "requires akmod-nvidia-open" from tainted, with disputes about dependency conflicts. **This is outdated (2025)** now that the default package ships the open module. — [Fedora discussion](https://discussion.fedoraproject.org/t/about-rpm-fusion-with-nvidia-open-and-pre-built-kmod/181838); [Fedora discussion: NvKmsKapiDevice](https://discussion.fedoraproject.org/t/nvidia-driver-not-loading-after-switching-gpu-failed-to-allocate-nvkmskapidevice/147114)
- RPM Fusion commands: `sudo dnf install akmod-nvidia`, `sudo dnf install xorg-x11-drv-nvidia-cuda` (CUDA userspace, nvidia-smi). Wait up to about 5 minutes for akmods to build, then check with `modinfo -F version nvidia` ("Module nvidia not found" means the build isn't finished). Secure Boot needs the kmod signed before install, or the driver is disabled. KMS (`nvidia-drm` modeset) is on by default. Disable it with `sudo grubby --update-kernel=ALL --args='nvidia-drm.modeset=0'`, and don't add `nvidia-drm.modeset=1` by hand because it conflicts with Fedora's simpledrm patch. `xorg-x11-drv-nvidia-power` provides suspend/resume services. — [RPM Fusion Howto/NVIDIA](https://rpmfusion.org/Howto/NVIDIA)
- Local check (RPM Fusion mirror, fc45 `updates`): `akmod-nvidia-620.85.02-1.fc45`, `kmod-nvidia-620.85.02-1.fc45`, `xorg-x11-drv-nvidia-620.85.02`, `-cuda-620.85.02`, `-cuda-libs`, `-power`, `nvidia-persistenced-620.85.02`, `nvidia-modprobe`, and `nvidia-settings`. The F45 release repo carries 615.78.08. `nvtop 3.4.0` is in Fedora updates. — [RPM Fusion F45 updates](https://download1.rpmfusion.org/nonfree/fedora/updates/45/x86_64/)
- Minimum driver for the RTX 5060 Ti: community reports put first support at the 575.51.02 beta (April 2025) and first stable at 575.57.08. Blackwell refuses the proprietary module ("requires use of the NVIDIA open kernel modules"). A Debian user got 580.76.05 working only with the MIT open module. — [NVIDIA forums 575 feedback](https://forums.developer.nvidia.com/t/575-release-feedback-discussion/330513); [GamingOnLinux 575.51.02](https://www.gamingonlinux.com/2025/04/nvidia-575-51-02-beta-driver-brings-nvidia-smooth-motion-support-to-linux-geforce-rtx-5060-series-announced); [NVIDIA forums Debian 12](https://forums.developer.nvidia.com/t/driver-for-nvidia-rtx-5060-ti-16-gb-on-os-debian-12-doesnt-work/342945). Either way, 620.85.02 is far beyond that minimum.
- NVIDIA CUDA Installation Guide (CUDA **13.5**): lists Fedora 44 only (kernel 6.19.2, GCC 16.0.1, glibc 2.43). The x86_64 host-compiler range is GCC 6.x through 16.x. Fedora 44 also offers `gcc15-c++`, which you can select with `NVCC_CCBIN`. Install with `dnf config-manager addrepo --from-repofile=https://developer.download.nvidia.com/compute/cuda/repos/<distro>/x86_64/cuda-<distro>.repo` then `dnf install cuda-toolkit`. That installs the toolkit only, with no driver. — [CUDA Installation Guide for Linux](https://docs.nvidia.com/cuda/cuda-installation-guide-linux/index.html)
- Earlier CUDA 13.2.1 failed with GCC 16 even with `--allow-unsupported-compiler`, because of newer libstdc++ built-ins. That was fixed by 13.5's GCC 16 support, but it shows the pattern: a new Fedora GCC breaks nvcc until NVIDIA catches up. — [NVIDIA forums: GCC 15/16 on Fedora 44](https://forums.developer.nvidia.com/t/using-gcc-15-for-nvcc-on-fedora-44/373283)
- Local check: `https://developer.download.nvidia.com/compute/cuda/repos/fedora45/x86_64/` exists (index generated 2026-11-26) but contains only `datacenter-gpu-manager`/DCGM packages: no `cuda-toolkit`, no `nvidia-open`. The `fedora44` repo carries `nvidia-open` up to 620.70.10. — [NVIDIA fedora45 repo](https://developer.download.nvidia.com/compute/cuda/repos/fedora45/x86_64/)
- Local check: host GCC is 16.2.1 (fc45), and CUDA 13.5 accepts GCC up to 16.x.

### Inferences
- **Recommended install for balaur** (packages to add to `packages.txt`, RPM Fusion nonfree enabled from `install.sh`): `akmod-nvidia xorg-x11-drv-nvidia-cuda nvidia-persistenced nvtop`. Skip `nvidia-settings` and the `-xorg-libs` pieces where you can; `xorg-x11-drv-nvidia` will pull some X-related files, which is harmless.
- **Don't mix** RPM Fusion's driver with NVIDIA's repo driver. The usual pattern is the driver from RPM Fusion plus only `cuda-toolkit-13-x` (or just `cuda-nvcc-13-x cuda-cudart-devel-13-x libcublas-devel-13-x`) from NVIDIA's fedora44 repo, with `exclude=nvidia-*,kmod-nvidia*,*nvidia-driver*` on the NVIDIA repo. Pin to fedora44 until a fedora45 toolkit appears.
- The toolkit is needed only to **build** llama.cpp with `-DGGML_CUDA=ON -DCMAKE_CUDA_ARCHITECTURES=120` (sm_120 = consumer Blackwell; CUDA 12.8+ supports it). At runtime the binary needs only `libcudart`/`libcublas` (from the toolkit or bundled) plus the driver's `libcuda`. An alternative with fewer moving parts on the host: llama.cpp's existing **Vulkan** backend (already used on balaur per memory) also runs on NVIDIA through the proprietary Vulkan ICD in `xorg-x11-drv-nvidia`, with no CUDA toolkit at all. Benchmark Vulkan against CUDA on this card before committing to the toolkit.
- **Kernel-update risk:** akmods rebuild on the first boot of a new kernel (or at install time through the kernel-install hook). Breakage happens when a new Fedora kernel (here 7.x) lands before NVIDIA or RPM Fusion support it. Keep at least one older kernel (`installonly_limit` ≥ 3, the Fedora default) and check `modinfo -F version nvidia -k <new>` before rebooting. `balaur-status` could flag a missing nvidia module for the newest installed kernel.
- **Headless compute-only and keeping amdgpu on the console:** kmscon binds to the first DRM device. amdgpu is built in and probes early, while nvidia-drm loads later as a module, so card0 should stay the 890M. To keep NVIDIA out of display entirely, `nvidia-drm.modeset=0` via grubby is the documented switch, and it does not affect CUDA. Verify which `/dev/dri/card*` kmscon uses after install. Nothing needs nvidia-drm here.
- **Secure Boot** is disabled (local check), so skip MOK. If it is turned on later, follow RPM Fusion's Secure Boot howto (`kmodgenca` + `mokutil --import`) *before* the akmod build.
- Enable `nvidia-persistenced` so the GPU stays initialised between llama-server runs. This avoids roughly 1–2 s of init and some power-state oscillation. llama-server keeps the device open anyway while it runs.

### Gaps
- I did not fetch RPM Fusion's CUDA howto page. Whether RPM Fusion has an F45-specific note about GCC 16 and nvcc is unverified.
- No date is known for NVIDIA adding `cuda-toolkit` to the fedora45 repo.

## 4. Idle power and runtime power management

### Takeaway
Expect roughly 8–25 W idle for a headless desktop Blackwell card in P8. RTD3 (powering the GPU down fully) is **off by default on desktops** and needs ACPI `_PR0`/`_PR3` power resources for the slot, which an OCuLink eGPU with its own dock PSU almost certainly lacks. So expect the card to sit in P8, not D3cold. Cap power with `nvidia-smi -pl`: the 5060 Ti defaults to 180 W with a 150 W floor.

### Cited Findings
- NVIDIA driver README (580.95.05): RTD3 needs Turing or newer, plus platform ACPI `_PR0`/`_PR3`, kernel ≥ 4.18 and `CONFIG_PM`. `NVreg_DynamicPowerManagement` defaults to 0x03, which means fine-grained on Ampere+ **notebooks** and **disabled on all desktops**. 0x02 enables fine-grained manually, and the `power/control` attribute must be set to `auto`. — [NVIDIA README: Dynamic Power Management](https://download.nvidia.com/XFree86/Linux-x86_64/580.95.05/README/dynamicpowermanagement.html)
- RTX 5060 Ti power limit: the default is 180 W and the minimum settable is 150 W. In one test, capping cut draw to 147 W with token generation unchanged at 80.4 tok/s. — [InventiveHQ](https://inventivehq.com/blog/gpu-power-limit-tokens-per-watt)
- Headless idle on other NVIDIA cards ranges from 8–10 W up to 20–32 W, depending on driver. Cards sometimes get stuck in a high P-state after LLM use, and `nvidia-smi -r` brought one 3090 back to 7–8 W. Drivers 570+ raised idle on some cards. — [NVIDIA forums headless idle](https://forums.developer.nvidia.com/t/high-idle-power-consumption-in-headless-server-without-monitor-connected/311064); [NVIDIA forums 570 idle](https://forums.developer.nvidia.com/t/increased-idle-consumption-with-driver-570/321460?page=2); [575: 3090 idling over 100 W](https://forums.developer.nvidia.com/t/575-3090-idling-at-over-100-watts/339427)
- A 5070 Ti idled at just over 20 W in a review. Blackwell idle comparison thread: — [TechPowerUp forum](https://techpowerup.com/forums/threads/is-your-5000-series-nvidia-card-efficient-idle-power-draw-comparison-5070-5070ti-5080-5090-others.335972/unread)
- One forum report says an RTX 5060 power limit was stuck at 50 W on 575.57.08 (open) / Ubuntu 25.04. That was a 2025 driver bug and may be fixed. — [NVIDIA forums](https://forums.developer.nvidia.com/t/rtx5060-power-limit-stuck-on-50w-with-nvidia-open-driver-575-57-08-on-ubuntu-25-04/337930)

### Inferences
- A persistent `nvidia-smi -pl 150`, run from a small systemd oneshot after `nvidia-persistenced`, is a cheap efficiency step. Token generation is bandwidth-bound (448 GB/s GDDR7), so a lower power cap barely slows it.
- The dock PSU also draws at the wall. Measure the whole eGPU at idle with a wall meter. If idle cost matters, switch the dock off when not in use, which means a host reboot each time because there is no hot-plug.
- ASPM L1 on the eGPU link saves a little at idle but is a common source of AER errors on long or passive links. Turn it off if errors appear.

### Gaps
- I found no measured headless Linux idle figure for the RTX 5060 Ti specifically.

## 5. Verification commands

### Takeaway
Check the link (speed, width, errors), the driver (open module, version), BAR size and bandwidth after install, and again under sustained load.

### Cited Findings
- `nvidia-smi pci -gErrCnt` shows PCIe replay and recovery counters. A rising `L0_TO_RECOVERY_COUNTER` was the tell-tale sign of a bad OCuLink link. — [NVIDIA forums "Crashing eGPU"](https://forums.developer.nvidia.com/t/crashing-egpu/336319)
- `modinfo -F version nvidia` confirms the akmod built. — [RPM Fusion Howto/NVIDIA](https://rpmfusion.org/Howto/NVIDIA)
- `nvidia-smi --query-gpu=power.draw,pstate --format=csv` over several minutes checks idle state. — [search summary of NVIDIA forum threads](https://forums.developer.nvidia.com/t/high-idle-power-consumption-in-headless-server-without-monitor-connected/311064)

### Inferences (a standard checklist, not individually sourced)
- `lspci -nnk -d 10de:` shows the GPU bound to `nvidia`. `sudo lspci -vv -s <gpu> | grep -E 'LnkCap|LnkSta'` should read `16GT/s, Width x4`. Note that idle Blackwell may downtrain to 2.5GT/s to save power, so check under load.
- `cat /sys/module/nvidia/version`; `modinfo nvidia | grep -i license` shows "Dual MIT/GPL" for the open module.
- `nvidia-smi -q | grep -iA3 -E 'Link|BAR1|Persistence|Power Limit'` and `nvidia-smi -q -d PERFORMANCE` (throttle reasons).
- `journalctl -k | grep -E 'NVRM|Xid|AER'`. Xid 79 means the GPU fell off the bus, and AER "Corrected" floods point to signal integrity.
- Bandwidth: build `nvbandwidth` from github.com/NVIDIA/nvbandwidth (needs the CUDA toolkit), or `bandwidthTest` from cuda-samples. Expect about 6–7 GB/s host-to-device at Gen4 x4 and about 3 GB/s at Gen3 x4. These are typical figures, not sourced for this exact setup.
- Stability soak: run `llama-bench` or a long llama-server generation for 30+ minutes while watching `nvidia-smi pci -gErrCnt` and `journalctl -kf`.

### Gaps
- I found no source that measured nvbandwidth over OCuLink with an RTX 5060 Ti.
