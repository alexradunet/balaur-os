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
- **No system clipboard:** kmscon has no OSC 52, so copies live in tmux buffers (`prefix =` to pick one). Each copy is also written to `/run/user/<uid>/clip.txt`; in Chromium (`gui chromium-browser`) open `file:///run/user/1000/clip.txt`, reload, then Ctrl+A, Ctrl+C. `clip FILE` (or `cmd | clip`) does the same for a file.
