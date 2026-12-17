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
| `install.sh`     | —                             | Installs packages, symlinks configs, reloads tmux |

## tmux + kmscon cheat sheet

- **Mouse:** click a pane or window to focus it. Drag a border to resize. Use the wheel to scroll back. Drag to select, which copies to the tmux buffer. Double-click copies a word and triple-click copies a line. Middle-click pastes.
- **Scrollback:** kmscon's `Shift+PgUp` doesn't help inside tmux. Use the wheel or `prefix [`.
- **Reload config:** `prefix r`.
- **No system clipboard:** kmscon has no OSC 52, so copies live in tmux buffers (`prefix =` to pick one).
