---
name: model
description: The local LLM that runs you - llama-server, the model files, its flags, GPU memory, the API key.
  Use for questions about the model, its speed or memory, or changing how it is served.
---
# The model (llama-server)

- Unit: `~/.config/systemd/user/llama-server.service` (repo `systemd/llama-server.service`). Its `ExecStart`
  has the model path, context size (262144), sampling and the multimodal projector. Read it, don't guess.
- Model: Qwen4-35B-A3B, huihui-ai abliterated, Unsloth UD-IQ4_XS (with UD-Q6_K_XL's Q8_0 engram table), in
  `~/.local/share/models/Qwen4-35B-A3B-abliterated/`. Shard 1 goes to the iGPU, shard 2 (engram table) is
  mmapped on the CPU. Why: comments in `bin/llama-setup`.
- Build: llama.cpp, Vulkan (RADV), built from source by `bin/llama-setup` at `TAG=`, into `~/.local/bin`.
- Serving: `0.0.0.0:8080` (LAN and WireGuard only; firewalld port opened by `install.sh`), key in
  `~/.config/llama-server/api-keys` (never print it, never put it in the repo). `/health` needs no key:
  `curl -s localhost:8080/health`. barec gets the key from the `bin/barec` wrapper, and it is stripped from
  your commands.
- GPU memory: 8 GB carve-out plus GTT up to 46 GiB (`etc/modprobe.d/ttm.conf`). Use
  `cat /sys/class/drm/card1/device/mem_info_{vram,gtt}_used` and `free -h`.
- Speed and load: `journalctl --user -u llama-server -n 50` (prompt and eval tokens per second per request).

**Never stop, restart or reconfigure-and-restart `llama-server` yourself**: you run on it, so your turn dies
with it. Change the unit or `llama-setup` in the repo, commit, then ask alex to run
`systemctl --user restart llama-server` (and `llama-setup` first if the build or model changed).
