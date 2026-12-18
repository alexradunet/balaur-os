---
name: console
description: The terminal desktop - kmscon, the VTs, tmux and its look and keys, fonts, the GUI escape hatch
  (cage, Chromium), clipboard. Use for anything about what alex sees, types or clicks.
---
# The console desktop

- **VTs** (`bash/vt.sh`): tty1 the tmux session `main` (the main interface), tty2 a plain shell, tty3 the GUI
  host (`gui --host`). Switch with Ctrl+Alt+F1..F3.
- **kmscon** (`etc/kmscon/kmscon.conf`): `TERM=kmscon`, truecolor, mouse. It has no ligatures, no OSC 52
  clipboard, no colour emoji, no sixel, no undercurl or strikethrough (verified with `infocmp -x kmscon`):
  never suggest a fix that needs them. Restarting `kmsconvt@tty1` ends alex's session: ask.
- **Fonts**: Cascadia Code NF → Noto Emoji → Unifont, a fontconfig fallback list in `kmscon.conf`.
  `glyph-test` shows what renders.
- **tmux** (`tmux/tmux.conf`, reload with `prefix r` or `tmux source-file ~/.config/tmux/tmux.conf`): prefix
  C-b, prefix-free Alt keys, Catppuccin Mocha. The palette is shared with `kmscon.conf`: crust #11111b,
  mantle #181825, base #1e1e2e, surface #313244, overlay #6c7086, text #cdd6f4, mauve #cba6f7 (active),
  blue #89b4fa, green #a6e3a1, yellow #f9e2af (attention), red #f38ba8. A new key also goes in the hint bar
  (`status-format[1]`), which is hardcoded. Your popup is `Alt+a` / `prefix a` (`bin/barec-session`).
- **GUI**: `gui APP` runs it full screen on tty3 under cage; `chromium` (prefix b) starts or shows Chromium
  there, drivable over DevTools on :9222. Clipboard goes tmux → GUI only (`clip`, the clip file).
- **Media in a pane**: `play` (mpv as text), `chafa` for images.

Consistency is a rule here: a change to one tool should match the others' colours, keys and mouse behaviour.
