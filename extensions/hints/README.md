# hints

## What

Two things in tmux, where the head balaur runs (the session `balaur`):

- A second status row that always shows the keys to know: balaur's `/compact`, `/yolo`,
  `$ cmd` and Ctrl+D, and tmux's detach, window list, scroll and key list.
- A spinner (`- \ | /`) and the word "working" at the right of that row while balaur
  is answering. The `UserPromptSubmit` hook runs `./state busy`, which sets the tmux pane
  option `@balaur_busy` on balaur's own pane; the `Stop` hook runs `./state`, which
  removes it. The status row redraws once a second (`status-interval 1`), and the frame
  is the current second modulo 4. Each pane has its own mark, so a sub-agent in its own
  session shows its own spinner.

Outside tmux (`TMUX_PANE` unset) the hook does nothing. In a status format, write
modulus as `#{e|m:a,b}`: tmux runs strftime on the line first, and it eats `%:`.

## Test

    ./check

It starts a throwaway tmux server, marks a pane busy and idle, and loads and unloads
`tmux.conf`. It prints `ok`.

## Needs

- tmux (in the base).
- A `source-file` line in `~/.tmux.conf` that loads this `tmux.conf` when a tmux server
  starts. The installer writes one for the shipped extensions
  (`/usr/local/share/balaur/extensions/*/tmux.conf`) and one for yours
  (`~/.balaur/extensions/*/tmux.conf`).

## Remove

1. `tmux source-file <this folder>/tmux.off.conf`: the rows and the redraw go back to
   tmux's defaults.
2. For the shipped copy: delete the folder from `extensions/` in the repository and run
   `doas balaur-ship`. For your own copy: `mv` it to `~/.balaur/extensions.off/`.
3. A pane that was busy when the hooks went away keeps its mark until it ends, or until
   `tmux set-option -pu -t <pane> @balaur_busy`.
