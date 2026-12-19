---
name: keybindings
description: Who owns which key and mouse action, and how to keep keys, mouse, clipboard and colours the same
  in every tool. Use before adding or changing a key binding, and when adding or configuring any tool that
  takes keys (an editor, a browser, a TUI), so nothing it needs is hidden by kmscon or tmux.
---
# Keys: one layout everywhere

A key goes to the outermost layer that binds it; the program inside never sees it. Layers, outer first:

1. **kmscon** (`kmscon --help`, "Grabs"): Ctrl+Alt+F1..F12 (VTs), Shift+Up/Down/PgUp/PgDn (its scrollback),
   Ctrl+plus / Ctrl+minus (font size), Ctrl+Logo+Left/Right/Return/Backspace, Logo+plus/minus.
2. **tmux**: only its prefix, **Ctrl+Space** (`tmux list-keys -T prefix` for what follows it), and the mouse:
   double/triple click copy a word/line, middle click pastes the tmux buffer, drag selects, wheel scrolls,
   in every pane. Nothing in the root table but tmux's own mouse defaults (`tmux list-keys -T root`).
3. **The program.** Every other key, with its upstream defaults.

## Rules

- **No prefix-free tmux keys.** A key bound with `bind -n` is taken from every program, so don't add one,
  for any convenience. tmux keys go after the prefix. Then programs keep all their defaults, their docs
  and tutorials apply as written, and no remaps are needed.
- **Don't remap a program's defaults** to fit tmux or another program. If a program's key is hidden by
  kmscon (the list above), use its other binding for the same action, and note it in the table below.
- **Ctrl+Space stays free in programs.** When configuring a tool, never bind C-Space (or C-@, the same NUL).
- **A new tmux key:** after the prefix, then add it to the hint bar (`status-format[1]` in
  `tmux/tmux.conf`), and the README's Keys line.
- **Same idea, same key** where a program lets you choose: vi-style motions (hjkl, / search, n/N), q or
  Esc to leave, C-l for a URL or location bar.
- **Clipboard is tmux buffers** in every tool (kmscon has no OSC 52): copy with `tmux load-buffer -w -`
  (`-w` also reaches SSH clients), paste with `tmux save-buffer -`. Never xsel, wl-copy or xclip.
- **Mouse on** in every tool that has it; tmux's click actions above still come first.
- **Colours:** Catppuccin Mocha (palette in the console skill); use the tool's built-in theme by that name.

## Checking a tool

1. Get its default keymap **for the installed version**: man page, `--help`, its docs, or the source at that
   tag (Helix: `helix-term/src/keymap/default.rs`). Don't go from memory.
2. Look for C-Space / C-@ and the kmscon keys above. Anything found goes in the table below.
3. Set its clipboard, mouse and theme by the rules, in its config in this repo.
4. `./install.sh`, then test in a scratch tmux session: `tmux new -d -s keytest 'PROG FILE'`,
   `tmux send-keys -t keytest KEYS`, `tmux capture-pane -p -t keytest`, `tmux kill-session -t keytest`.
   `send-keys` skips tmux's own bindings, so it tests the program's side; the tmux side is `list-keys`.

## Keys a program loses

| Tool | Key | Taken by | Use instead |
|------|-----|----------|-------------|
| vim, Neovim | Shift+Up/Down (page up/down) | kmscon scrollback | PgUp/PgDn, C-b/C-f |
| bash | C-Space set-mark | tmux prefix | press it twice (sends it on) |
| any | double/triple/middle click | tmux copy/paste | the same tmux buffers the tool uses |
| Chawan | M-z | the `cha-pane` agent hook (`chawan/config.toml`) | unbound by default, nothing lost |
