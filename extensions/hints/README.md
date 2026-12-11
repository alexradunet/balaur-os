# hints

## What

Six things in tmux, where the head balaur runs (the session `balaur`):

- A second status row with the keys to know, which follows tmux's state as a key bar
  does. Most of the time it shows balaur's `/new`, `/resume`, `/model`, `/compact`, `/yolo`, `$ cmd`, `$` alone
  for a shell and Ctrl+D, which leaves, and tmux's scroll and Ctrl+B then Q, which quits
  balaur. Those two keys belong to the `head` extension; this row only names them. After
  Ctrl+B it shows the keys that can come next (new window, windows, sessions, balaur,
  quit balaur, detach, scroll, split, zoom, close, all keys). In scroll
  (copy) mode it shows the scroll, search and copy keys, for tmux's emacs or vi keys. In
  a window or session list (Ctrl+B then W or S) it shows the list keys. The format reads
  the tmux flags `client_prefix` and `pane_mode`; nothing runs.
- A spinner (`- \ | /`) and the word "working" at the right of that row while balaur
  is answering. The `UserPromptSubmit` hook runs `./state busy`, which sets the tmux pane
  option `@balaur_busy` on balaur's own pane; the `Stop` hook runs `./state`, which
  removes it. The status row redraws once a second (`status-interval 1`), and the frame
  is the current second modulo 4. Each pane has its own mark, so a sub-agent in its own
  session shows its own spinner.
- A notice while balaur asks you about a call, at the left of that row in place of the
  keys and the spinner: ` ASKING  balaur waits for your answer  y yes  Enter no`. The core
  runs the `Notification` hook just before its question and again after your answer;
  `./state notice` sets the pane option `@balaur_asking` on the first and removes it on
  the second. The start and the end of a turn remove it too. It is at the left because
  the right of the row is cut on a narrow terminal (the spinner shows from about 138
  columns on).
- The model that answers and how full its context is, at the right of tmux's own first
  row: `qwen3 @ home 31%`, the model, the name of its provider profile, and the share of
  the context window the last request filled. The hooks (`SessionStart`, `UserPromptSubmit`,
  `Stop`, `ModelChange`) hand `./state` the event, and it notes both on balaur's pane, in
  the options `@balaur_model` and `@balaur_ctx`. So the row is right when balaur starts,
  after each turn, after `/model`, and after `/new` and `/resume`. The percentage shows
  only when the provider's file gives a `context_window` and a reply has said what the
  server read; after `/compact` it is the old one until the next turn ends. Of a model's
  name only letters, digits and `. _ : / @ -` are shown, 48 characters at most: a server
  names its models, and tmux would read `#[...]` in a name as a style.
- The other sessions, after that and before the clock:
  `sessions: build sub1`. They are the agent's jobs and sub-agents. The format loops over
  the sessions (`#{S:...}`) and leaves out the one you are looking at; a session whose
  balaur is working is yellow (the same `@balaur_busy` mark), and one whose balaur asks
  you something is red with a `?` after its name: `sub1?` (the `@balaur_asking` mark).
  Ctrl+B then S goes to one. A parent balaur reads the same mark to learn that its
  sub-agent asks (the `sub-agents` skill).
- Ctrl+B then B, which comes back to balaur: the first window of the session `balaur`
  (`switch-client -t '=balaur:^'`), from another session or another window.

Outside tmux (`TMUX_PANE` unset) the hook does nothing. In a status format, write
modulus as `#{e|m:a,b}`: tmux runs strftime on the line first, and it eats `%:`. For
the same reason a `%` in hint text is `#{a:37}`, and a comma in hint text would end a
branch of `#{?...}`.

## Test

    ./check

It starts a throwaway tmux server, marks a pane busy and idle, marks it as asking and
takes the mark away (with the answer, and with the end of a turn), notes a model on it
(with and without a percentage, and with a name that tries to bring a style), loads and
unloads `tmux.conf`, and checks the row in scroll mode (emacs and vi keys), in a window
list and while balaur asks, that a second session is listed (yellow when its balaur
works, red with a `?` when it asks), and that Ctrl+B then B is bound. It prints `ok`. Pressing
keys after Ctrl+B needs an attached client, so the check can't test that.

## Needs

- tmux and `jq` (in the base).
- A `source-file` line in `~/.tmux.conf` that loads this `tmux.conf` when a tmux server
  starts. The installer writes one for the shipped extensions
  (`/usr/local/share/balaur/extensions/*/tmux.conf`) and one for yours
  (`~/.balaur/extensions/*/tmux.conf`).

## Remove

1. `tmux source-file <this folder>/tmux.off.conf`: the rows and the redraw go back to
   tmux's defaults, and Ctrl+B then B is unbound.
2. For the shipped copy: delete the folder from `extensions/` in the repository and run
   `doas balaur-ship`. For your own copy: `mv` it to `~/.balaur/extensions.off/`.
3. A pane keeps what the hooks noted on it until it ends: `@balaur_model`, `@balaur_ctx`,
   and `@balaur_busy` or `@balaur_asking` if it was busy or asking when the hooks went away. Nothing shows them once the
   rows are gone; `tmux set-option -pu -t <pane> @balaur_model` removes one.
