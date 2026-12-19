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
2. **tmux, prefix-free** (`tmux list-keys -T root`): Alt+arrows (pane focus), Alt+n (new window),
   Alt+, Alt+. (prev/next window), Alt+\ Alt+- (splits), Alt+z (zoom), Alt+a (barec sidebar), Alt+x (close).
   Mouse: double/triple click copy a word/line, middle click pastes the tmux buffer, drag selects, wheel
   scrolls, in every pane.
3. **tmux prefix** C-b (`tmux list-keys -T prefix`): programs lose C-b itself (use PgUp, or Left in bash).
4. **The program.** Everything else.

## Rules

- **tmux wins.** The Alt keys above are the window manager and work the same everywhere; never rebind them
  in a program, and never move them to suit one program. A program's binding they hide moves inside that
  program, in its config in this repo, with a comment `was A-x`.
- **Where it moves:** the shifted Alt key if free (Alt+a → Alt+A, Alt+, → Alt+<), else a key with the same
  meaning in that program, else hjkl for what was on arrows. Never Alt+[ or Alt+]: Esc [ starts every CSI.
- **A new tmux key** (root or prefix): first check it against every tool in the table below and bash's
  readline (`bind -p`), then add it to the hint bar (`status-format[1]` in `tmux/tmux.conf`), this skill and
  the README cheat sheet's Keys line.
- **Same idea, same key:** vi-style motions (hjkl, / search, n/N), q or Esc to leave, C-l for a URL or
  location bar. Pick these first when a program lets you choose.
- **Clipboard is tmux buffers** in every tool (kmscon has no OSC 52): copy with `tmux load-buffer -w -`
  (`-w` also reaches SSH clients), paste with `tmux save-buffer -`. Never xsel, wl-copy or xclip.
- **Mouse on** in every tool that has it; tmux's click actions above still come first.
- **Colours:** Catppuccin Mocha (palette in the console skill); use the tool's built-in theme by that name.

## Checking a tool

1. Get its default keymap **for the installed version**: man page, `--help`, its docs, or the source at that
   tag (Helix: `helix-term/src/keymap/default.rs`). Don't go from memory.
2. List every default on a kmscon or tmux key above (grep for `A-`, `M-`, `Alt`, `C-b`, arrows with Alt).
3. Move each one by the rules, in the repo config, with a `was` comment; add a row below.
4. `./install.sh`, then test in a scratch tmux session: `tmux new -d -s keytest 'PROG FILE'`,
   `tmux send-keys -t keytest KEYS`, `tmux capture-pane -p -t keytest`, `tmux kill-session -t keytest`.
   `send-keys` skips tmux's own bindings, so it tests the program's side; the tmux side is `list-keys`.

## Known moves

| Tool | Default hidden by | Moved to |
|------|-------------------|----------|
| Helix | A-left/right/up/down, A-n (tree: siblings, expand, shrink) | A-h / A-l / A-k / A-j (A-p, A-o, A-i still work) |
| Helix | A-. repeat motion, A-, drop primary selection | A-> , A-< |
| Helix | A-minus merge selections | A-= |
| Helix | A-a select all siblings, A-x shrink to line | A-A, A-X |
| Helix | C-b page up | PgUp (or C-u half page) |
| Chawan | M-a add bookmark | M-B (next to M-b, open bookmarks) |
| Chawan | M-z | the `cha-pane` agent hook: `send-keys` reaches it, a person's Alt+z zooms |
| bash | M-. last argument, M-n history search | Esc then . (typed slower than escape-time), `!$` |
