---
name: console
description: The terminal desktop - kmscon, the VTs, tmux and its look and keys, fonts, clipboard, media and
  the browser in a pane. Use for anything about what alex sees, types or clicks.
---
# The console desktop

- **Terminal only:** no GUI, Wayland or X, and none to add: everything runs as text in kmscon and tmux.
  When a task seems to need a GUI, find the terminal way, or tell alex there is a gap.
- **VTs** (`bash/vt.sh`): tty1 the tmux session `main` (the main interface), tty2 and up a plain shell.
  Switch with Ctrl+Alt+F<n>.
- **kmscon** (`etc/kmscon/kmscon.conf`): `TERM=kmscon`, truecolor, mouse. It has no ligatures, no OSC 52
  clipboard, no colour emoji, no sixel, no undercurl or strikethrough (verified with `infocmp -x kmscon`):
  never suggest a fix that needs them. Restarting `kmsconvt@tty1` ends alex's session: ask.
- **Fonts**: Cascadia Code NF → Noto Emoji → Unifont, a fontconfig fallback list in `kmscon.conf`.
  `glyph-test` shows what renders.
- **tmux** (`tmux/tmux.conf`, reload with `prefix r` or `tmux source-file ~/.config/tmux/tmux.conf`): prefix
  C-b, prefix-free Alt keys, Catppuccin Mocha. The palette is shared with `kmscon.conf`: crust #11111b,
  mantle #181825, base #1e1e2e, surface #313244, overlay #6c7086, text #cdd6f4, mauve #cba6f7 (active),
  blue #89b4fa, green #a6e3a1, yellow #f9e2af (attention), red #f38ba8. A new key also goes in the hint bar
  (`status-format[1]`), which is hardcoded. Your sidebar is `Alt+a` / `prefix a` (`bin/barec-session`).
- **Clipboard**: tmux buffers (`prefix =` to pick, `prefix ]` to paste); `clip FILE` loads a file into one.
  Over SSH, copies also reach the device's clipboard (OSC 52); kmscon itself has none.
- **Media in a pane**: `play` (mpv as text), `chafa` for images. **Browser**: Chawan, `cha URL`; prefix b
  opens or focuses the Chawan pane that agents drive with `cha-pane` (web skill).

Consistency is a rule here: a change to one tool should match the others' colours, keys and mouse behaviour.
Keys, mouse and clipboard in any tool: the keybindings skill.
