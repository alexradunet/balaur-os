# balaur — Fedora configuration

My Fedora setup, rebuilt from a minimal install.

## Base system

- Fedora 45, **Minimal Install** + *network* and *standard* tool groups.
- Time zone: **Europe/Bucharest** (Brașov). `install.sh` sets it, so a rebuild does not go back to UTC.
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

### Or from the balaur installer ISO

`iso/build.sh` makes `~/Downloads/balaur-iso/balaur.iso`: Fedora's netinst ISO (checked against Fedora's
signed checksums), with `iso/balaur.ks` and this repo as committed baked in by `mkksiso`. Needs `lorax` and
`pykickstart` (build-time only) and sudo. Write it to a USB stick (`sudo dd if=balaur.iso of=/dev/sdX bs=4M`).
The installer is Fedora's: pick the disk, create the user **alex**, connect the network. It installs the
same base plus `packages.txt`, and puts the repo in `~/Projects/balaur`; the first login runs `install.sh`.
Tested in a VM with `qemu-kvm`, `qemu-img` and `edk2-ovmf` (UEFI), kept installed on balaur for that and, like
`lorax`, not in `packages.txt` so installs from the ISO stay lean. For an unattended test, append `text`,
`autopart`, `clearpart --all --initlabel`, a `user --name=alex ... --plaintext` and `poweroff` to the kickstart.

## Layout

| Path             | Installed to                  | Notes                                  |
|------------------|-------------------------------|----------------------------------------|
| `tmux/tmux.conf` | `~/.config/tmux/tmux.conf`    | Tuned for kmscon: RGB, mouse, cursor shape |
| `packages.txt`   | —                             | Packages added on top of minimal install |
| `etc/kmscon/kmscon.conf` | `/etc/kmscon/kmscon.conf` (copied, sudo) | Console font fallback chain, mouse |
| `etc/hostname` | `/etc/hostname` (copied, sudo) | Static hostname: the machine is balaur without DHCP |
| `bin/glyph-test` | `~/.local/bin/glyph-test`     | Prints braille/sextants/octants/icons/emoji/truecolor samples |
| `bin/clip`       | `~/.local/bin/clip`           | Copies a file or stdin to a tmux buffer |
| `chawan/config.toml` | `~/.config/chawan/config.toml` | Chawan, the browser (`cha`); installed by `install.sh`, pinned |
| `bin/cha-pane`   | `~/.local/bin/cha-pane`       | Drives Chawan in a tmux pane for agents: open, go, follow N, click, type, read |
| `bash/vt.sh`     | `~/.bashrc.d/vt.sh`           | Login per console: tty1 tmux, the rest a shell |
| `helix/config.toml` | `~/.config/helix/config.toml` | Helix (`hx`), the editor: Catppuccin Mocha, tmux clipboard |
| `bash/editor.sh` | `~/.bashrc.d/editor.sh`       | `EDITOR=hx`, so git, gh and sudoedit open Helix |
| `bin/llama-setup` | `~/.local/bin/llama-setup`   | Builds llama.cpp (Vulkan) at a pinned tag, downloads the model |
| `systemd/llama-server.service` | `~/.config/systemd/user/` | Local LLM API + web UI on `127.0.0.1:8080` |
| `bin/barec`      | `~/.local/bin/barec`          | barec (system agent) with the llama-server key; binary built by `install.sh` |
| `bin/barec-session` | `~/.local/bin/barec-session` | Keeps barec running in the tmux session `barec`; shows it in the sidebar |
| `barec/AGENTS.md` | `~/.config/barec/AGENTS.md`  | What barec is told about this machine |
| `barec/SOUL.md`  | `~/.config/barec/SOUL.md`     | barec's voice: tone and stance, in every session |
| `barec/skills/`  | `~/.config/barec/skills`      | How this machine is run, one skill per kind of operation |
| `barec/jobs/check.md` | `~/.config/barec/jobs/check.md` | The daily check's task |
| `bin/balaur-status` | `~/.local/bin/balaur-status` | The machine's state now: failed units, errors, model, updates, drift |
| `bin/barec-triage` | `~/.local/bin/barec-triage`  | barec's report on a failed unit, into the inbox |
| `systemd/barec@.service` | `~/.config/systemd/user/` | Headless barec job from `~/.config/barec/jobs/NAME.md` |
| `systemd/barec-check.timer` | `~/.config/systemd/user/` | Runs `barec@check` daily at 09:00 |
| `systemd/barec-triage@.service`, `systemd/service.d/` | `~/.config/systemd/user/` | Triage of every failed user service |
| `etc/systemd/system/barec-triage@.service`, `.../service.d/` | `/etc/systemd/system/` (copied, sudo) | Triage of every failed system service |
| `etc/sudoers.d/balaur` | `/etc/sudoers.d/balaur` (copied, sudo, 0440) | Passwordless sudo for alex, so barec can act on the system |
| `etc/modprobe.d/ttm.conf` | `/etc/modprobe.d/ttm.conf` (copied, sudo) | Lets the iGPU use up to 46 GiB of RAM (GTT) |
| `etc/ssh/sshd_config.d/40-balaur.conf` | `/etc/ssh/sshd_config.d/` (copied, sudo) | SSH with keys only (copied once `authorized_keys` exists) |
| `iso/balaur.ks`, `iso/build.sh` | — | The installer ISO: kickstart and its build |
| `install.sh`     | —                             | Installs packages, symlinks configs, reloads tmux |

## Console fonts

`font-name` in `etc/kmscon/kmscon.conf` is a fontconfig fallback list, tried for each character:
**Cascadia Code NF** → Noto Emoji → Unifont (catch-all for the rest of Unicode).

- Cascadia Code NF has all of braille, sextants, octants, box/blocks and Nerd Font icons, so drawn graphics tile seamlessly.
- kmscon doesn't do text shaping, so **no ligatures on the console** with any font. Cascadia Code still has them in the terminal you SSH in from.
- kmscon can't draw the colour emoji font (COLRv1), so emoji render monochrome in the text colour.

## tmux + kmscon cheat sheet

- **Mouse:** click a pane or window to focus it. Drag a border to resize. Use the wheel to scroll back. Drag to select, which copies to the tmux buffer. Double-click copies a word and triple-click copies a line. Middle-click pastes.
- **Scrollback:** kmscon's `Shift+PgUp` doesn't help inside tmux. Use the wheel or `prefix [`.
- **Reload config:** `prefix r`.
- **Keys:** the tmux prefix is `Ctrl+Space` (`prefix` in this README), then: arrows focus a pane, `\` and `-` split, `c` new window, `n`/`p` next/previous, `z` zoom, `x` close, `a` barec, `b` browser. tmux binds nothing without the prefix, so every program keeps all its own keys (`barec/skills/keybindings/SKILL.md`: the rule, and the check for a new tool or key).
- **Editor:** Helix, `hx` (`EDITOR`). Copies go to tmux buffers, like everything else. `hx --tutor` to learn it.
- **Consoles:** tty1 = tmux (session `main`, the main interface; detaching logs out), tty2 and up = plain shell (`Ctrl+Alt+F2`, a way in if tmux breaks).
- **No system clipboard:** kmscon has no OSC 52, so copies live in tmux buffers (`prefix =` to pick one, `prefix ]` to paste). `clip FILE` (or `cmd | clip`) loads a file into one. Over SSH (Windows Terminal, Termux), copies also land in that device's clipboard via OSC 52.
- **Browser:** Chawan. `prefix b` opens it right of the current pane at a DuckDuckGo Lite search (`C-l` for a URL), or focuses it if open; `cha URL` anywhere. Links carry `[N]` markers. Agents drive that same pane with `cha-pane` (open, go, follow N, click, type, read), so you watch what they do; barec reads pages with `cha -d` (its `web` skill). Google search blocks non-JS browsers; DuckDuckGo Lite works. Images show over SSH from a sixel/kitty terminal, not in kmscon.

## Local LLM

Qwen4-35B-A3B, abliterated (huihui-ai), Unsloth UD-IQ4_XS quant (Q8_0 engram table), served by llama.cpp on the
Radeon 890M through Vulkan. The Fedora `llama-cpp` package is HIP-only and too old for Qwen4.

- First time: `./install.sh`, reboot (GPU memory limit), then `llama-setup` (build + ~53 GB download)
  and `systemctl --user start llama-server`. It starts at login after that.
- Use: web UI or OpenAI-compatible API at `http://192.168.50.123:8080` (`/v1/chat/completions`)
  from the LAN or WireGuard. Key: `cat ~/.config/llama-server/api-keys`; paste it once in the
  web UI settings, or send `Authorization: Bearer <key>`.
- Speed (measured): ~25 tok/s generation with MTP speculative decoding (~15 tok/s deep into a
  long context), ~340-370 tok/s prompt processing; 256K context.
- Update llama.cpp: bump `TAG` in `bin/llama-setup`, run it, restart the service.

## System agent (barec)

[barec](https://github.com/alexradunet/barec) is a small C agent: one loop, one `bash` tool. Here it runs as
alex against the local llama-server and has **passwordless sudo**, so it can administer the whole machine.
No sandbox, no confirmation prompts: everything the model runs goes straight to the system, and root
commands are logged (`journalctl _COMM=sudo`). Passwordless sudo also covers everything else alex runs.

- `install.sh` builds it at a pinned commit (`BAREC_REV`) into `~/.local/lib/barec`; `~/.local/bin/barec`
  is a wrapper that passes it the llama-server key. Bump `BAREC_REV` and re-run to update.
- **Always on:** barec runs in its own tmux session `barec`, started with the tmux server, working in `~`.
  `prefix a` opens it in a sidebar on the right of the current window (each window has its
  own); the same key closes it, and it keeps running. Quitting barec restarts it on the same conversation (`bin/barec-session`).
- **Headless:** put a task in `~/.config/barec/jobs/NAME.md`, then `systemctl --user start barec@NAME`
  (add a `barec@NAME.timer` to schedule it). Output: `journalctl --user -u barec@NAME`.
- **Fresh each boot:** a new tmux server starts a new session, so its context (date, `AGENTS.md`, skills) is
  current; `/new` in barec starts one by hand. Within a boot, quitting resumes the same one.
- **Knows the machine:** `barec/AGENTS.md` says what barec is, where things are and what to ask first;
  `barec/skills/` holds how each kind of operation is done here (apply-change, packages, services, diagnose,
  updates, model, console, keybindings, web), read only when a task matches. For the state now it runs `balaur-status`. Its
  memory is the repo: every lasting change goes through `install.sh` and a commit, so `git log` says what was
  done and why.
- **Inbox:** reports for you land in `~/.local/state/balaur/inbox/`, counted in a yellow `inbox N` pill in
  the tmux status bar. Ask barec what's new; it moves a report to `done/` once dealt with.
  - Every service, system and user, has `OnFailure=barec-triage@%n.service` (top-level `service.d/`
    drop-ins): a headless barec looks into the failure, changes nothing, and writes a report, at most one per
    unit per 6 hours (without the model, the report is the status and journal alone).
  - `barec-check.timer` runs `barec@check` daily at 09:00 (at the next login if missed): it runs
    `balaur-status`, looks into what it flags and writes a report only when something needs you.
  - User units, the timer included, run only while alex is logged in (no linger).
- Settings: `~/.config/barec/config.json` (written once by `install.sh`; barec edits it itself).

## Remote access

The router (ASUS RT-AX82U) does the network part, so nothing on balaur faces the internet:
its WireGuard server (VPN → VPN Server) lets clients into the LAN, and ASUS DDNS keeps
`balauros.asuscomm.com` on the home IP (clients: `Endpoint = balauros.asuscomm.com:51820`).
balaur has a DHCP reservation at 192.168.50.123.

- **SSH:** connect WireGuard, then `ssh alex@192.168.50.123`; `tmux attach -t main` gives the same session as the screen. Keys only.
