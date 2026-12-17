# balaur — Fedora configuration

My Fedora setup, rebuilt from a minimal install.

## Base system

- Fedora 45, **Minimal Install** + *network* and *standard* tool groups.
- Console: **kmscon** (`kmsconvt@.service`, replaces agetty on the VTs). It came with the install.
  - `TERM=kmscon`, truecolor, mouse on by default (select/copy/paste/wheel).
  - Optional overrides go in `/etc/kmscon/kmscon.conf` (see `/etc/kmscon/kmscon.conf.example`).

## Rebuild steps

1. Run the installer. It installs any missing packages from `packages.txt` (via `sudo dnf`), then links the configs:
   ```sh
   ./install.sh
   ```
   Packages: `iwlwifi-mvm-firmware` (Intel Wi-Fi), `tmux`, `git`.
2. Claude Code (native installer, goes to `~/.local/bin/claude`):
   ```sh
   curl -fsSL https://claude.ai/install.sh | bash
   ```

## Layout

| Path             | Installed to                  | Notes                                  |
|------------------|-------------------------------|----------------------------------------|
| `tmux/tmux.conf` | `~/.config/tmux/tmux.conf`    | Tuned for kmscon: RGB, mouse, cursor shape |
| `packages.txt`   | —                             | Packages added on top of minimal install |
| `etc/kmscon/kmscon.conf` | `/etc/kmscon/kmscon.conf` (copied, sudo) | Console font fallback chain, mouse |
| `bin/glyph-test` | `~/.local/bin/glyph-test`     | Prints braille/sextants/octants/icons/emoji/truecolor samples |
| `bin/clip`       | `~/.local/bin/clip`           | Copies a file or stdin to a tmux buffer and the clip file |
| `bin/chromium`   | `~/.local/bin/chromium`       | Starts Chromium on tty2 via `gui`, or switches to it if running; drivable by agents (DevTools :9222) |
| `bin/gui`        | `~/.local/bin/gui`            | Runs a GUI app full screen on tty2 (`gui --host` there) |
| `bash/gui-host.sh` | `~/.bashrc.d/gui-host.sh`   | Starts the GUI host when you log in on tty2 |
| `bin/llama-setup` | `~/.local/bin/llama-setup`   | Builds llama.cpp (Vulkan) at a pinned tag, downloads the model |
| `systemd/llama-server.service` | `~/.config/systemd/user/` | Local LLM API + web UI on `127.0.0.1:8080` |
| `etc/modprobe.d/ttm.conf` | `/etc/modprobe.d/ttm.conf` (copied, sudo) | Lets the iGPU use up to 46 GiB of RAM (GTT) |
| `etc/ssh/sshd_config.d/40-balaur.conf` | `/etc/ssh/sshd_config.d/` (copied, sudo) | SSH with keys only (copied once `authorized_keys` exists) |
| `systemd/novnc.service` | `~/.config/systemd/user/` | noVNC: the tty2 GUI in a browser on `:6080` (LAN/WireGuard only) |
| `install.sh`     | —                             | Installs packages, symlinks configs, reloads tmux |

## Console fonts

`font-name` in `etc/kmscon/kmscon.conf` is a fontconfig fallback list, tried for each character:
**Cascadia Code NF** → Noto Emoji → Unifont (catch-all for the rest of Unicode).

- Cascadia Code NF has all of braille, sextants, octants, box/blocks and Nerd Font icons, so drawn graphics tile seamlessly.
- kmscon doesn't do text shaping, so **no ligatures on the console** with any font. Cascadia Code still has them in GUI terminals.
- kmscon can't draw the colour emoji font (COLRv1), so emoji render monochrome in the text colour.

## tmux + kmscon cheat sheet

- **Mouse:** click a pane or window to focus it. Drag a border to resize. Use the wheel to scroll back. Drag to select, which copies to the tmux buffer. Double-click copies a word and triple-click copies a line. Middle-click pastes.
- **Scrollback:** kmscon's `Shift+PgUp` doesn't help inside tmux. Use the wheel or `prefix [`.
- **Reload config:** `prefix r`.
- **tty1 = terminal, tty2 = GUI:** log in on tty2 once per boot (`Ctrl+Alt+F2`); that starts the GUI host. Then `chromium` (or `prefix b`) on tty1 starts Chromium on tty2, or switches to it if it's running; `gui CMD` does the same for any app (one at a time). `Ctrl+Alt+F1` comes back; the app keeps running. Claude Code drives Chromium through the `chrome-devtools` MCP server. Its profile is `~/.local/share/chromium-main`, not `~/.config/chromium`.
- **No system clipboard:** kmscon has no OSC 52, so copies live in tmux buffers (`prefix =` to pick one). Each copy is also written to `/run/user/<uid>/clip.txt`; `gui` loads it into the app's clipboard at launch, so Ctrl+V in Chromium pastes the last tmux copy (one way only: cage has no data-control). Fallback: open `file:///run/user/1000/clip.txt`. `clip FILE` (or `cmd | clip`) does the same for a file. Over SSH (Windows Terminal, Termux), copies also land in that device's clipboard via OSC 52.

## Local LLM

Qwen4-35B-A3B, abliterated (huihui-ai), Unsloth UD-Q6_K_XL quant, served by llama.cpp on the
Radeon 890M through Vulkan. The Fedora `llama-cpp` package is HIP-only and too old for Qwen4.

- First time: `./install.sh`, reboot (GPU memory limit), then `llama-setup` (build + ~53 GB download)
  and `systemctl --user start llama-server`. It starts at login after that.
- Use: web UI or OpenAI-compatible API at `http://127.0.0.1:8080` (`/v1/chat/completions`).
- Speed (measured): ~25 tok/s generation with MTP speculative decoding (~15 tok/s deep into a
  long context), ~340-370 tok/s prompt processing; 256K context.
- Update llama.cpp: bump `TAG` in `bin/llama-setup`, run it, restart the service.

## Remote access

The router (ASUS RT-AX82U) does the network part, so nothing on balaur faces the internet:
its WireGuard server (VPN → VPN Server) lets clients into the LAN, ASUS DDNS tracks the home
IP, and at Gandi `balaur.space` is an `ALIAS` to the asuscomm.com name. balaur has a DHCP
reservation at 192.168.50.123.

- **SSH:** connect WireGuard, then `ssh alex@192.168.50.123`; `tmux attach` gives the same session as the screen. Keys only.
- **Browser (tty2):** with WireGuard on (or at home), open
  `http://192.168.50.123:6080/vnc.html?autoconnect=1&resize=scale`. Start the app first
  (`chromium` over SSH). No password: anyone on the home Wi-Fi can open it too.
- **VNC (tty2):** while an app runs on tty2, `gui` also runs wayvnc on `127.0.0.1:5900`.
  Tunnel it: `ssh -L 5900:127.0.0.1:5900 alex@192.168.50.123`, then point a VNC client at
  `localhost:5900`. Start the app from SSH with `chromium`: that also makes tty2 the active
  VT, which cage needs to draw.
