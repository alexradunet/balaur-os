description: How to extend tmux for yourself or the person (options, hooks that run when a program ends or goes silent, keys, logging a pane) as a folder you plug in and out, without changing tmux. Load it with `terminals` before changing how tmux behaves.

# Extending tmux

tmux is Alpine's package, used as shipped: never patch or rebuild it. It does not need
it. Everything tmux does is a command, and its configuration, its keys and its hooks
are those same commands written in a file. So you extend tmux from outside, the way
you extend yourself: with a folder that can be plugged in and taken out.

Everything below marked "tried" was run on an installed Balaur OS (tmux 3.8).

## A tmux extension is a balaur extension with a `tmux.conf`

    ~/.balaur/extensions/<name>/
      tmux.conf        the commands that switch it on
      tmux.off.conf    the commands that undo every one of them
      README.md        What / Test / Needs / Remove (the `extensions` skill)

The installer wrote `~/.tmux.conf` with two lines that load the `tmux.conf` of every
shipped and every plugged-in extension (`-q`: no complaint when there is none):

    source-file -q /usr/local/share/balaur/extensions/*/tmux.conf
    source-file -q ~/.balaur/extensions/*/tmux.conf

If the second line is missing (an older install), add it once:
`echo 'source-file -q ~/.balaur/extensions/*/tmux.conf' >> ~/.tmux.conf`.

tmux reads `~/.tmux.conf` only when its server starts, so tell a running server:

| Step | Commands |
| --- | --- |
| Write and try | In `~/.balaur/extensions.off/<name>/`. Try the file alone: `tmux source-file tmux.conf`, then `tmux source-file tmux.off.conf` |
| Plug in | `mv` the folder to `~/.balaur/extensions/`, then `tmux source-file ~/.tmux.conf` |
| Plug out | `tmux source-file ~/.balaur/extensions/<name>/tmux.off.conf`, then `mv` the folder to `extensions.off/` or `rm -r` it |

Moving the folder away is not enough: a hook, a key or an option stays in the running
server until a command removes it. That is what `tmux.off.conf` is for; write it at
the same time as `tmux.conf`, one undo line for each line.

| In `tmux.conf` | Its undo in `tmux.off.conf` |
| --- | --- |
| `set-option -g <option> <value>` | `set-option -gu <option>` |
| `set-hook -g <event> '<command>'` | `set-hook -gu <event>` |
| `bind-key <key> <command>` | `unbind-key <key>` |

## What you can build with (tried)

- **Options.** `remain-on-exit on` keeps a pane after its program ends, so you can
  still read its last screen and its exit status:
  `tmux display-message -p -t <name> '#{pane_dead} #{pane_dead_status}'`.
- **Hooks.** A command tmux runs at an event. `pane-died` fires when a program ends;
  `alert-silence` when a window that is being watched stops printing. With `run-shell`
  the command can be any program, and `#{...}` formats fill in what happened.
- **Formats.** `tmux display-message -p -t <name> '#{window_activity}'` prints when the
  window last produced output (seconds since 1970). Compared with `date +%s`, it tells
  you how long a program has been quiet, with no hook at all.
- **Keys.** `bind-key B <command>` gives the person Ctrl+B then B. Keys are theirs:
  add one only when they asked, and never change one that exists.
- **Logging a pane.** `tmux pipe-pane -t <name> -o 'cat >> <file>'` sends everything
  the pane prints from now on to a program; the screen alone forgets what scrolled away.
- **A program on a pipe.** `tmux -C attach -t <name>` is control mode: commands go in
  on stdin, and answers come back between `%begin` and `%end` lines. It is the way for
  a tool you write to hold a conversation with tmux.

- **Status rows.** `set-option -g status 2` (up to 5) gives more rows; each one is
  `status-format[N]`. A pane option you set from a script (`set-option -p -t
  "$TMUX_PANE" @name 1`) can be read in a format (`#{?@name,shown,}`), so a balaur hook
  can show your state there. tmux's own state is there too: `#{?client_prefix,...}`
  after Ctrl+B, `#{pane_mode}` (`copy-mode`, `tree-mode`). `#{S:...}` repeats a format
  for every session, and `#{?session_attached,,...}` leaves out the one the person is
  looking at. The shipped `hints` extension uses all of these: read it.
- **Formats run strftime first.** `%S` in a status row is the second, so a frame can be
  `#{e|m:%S,4}`. Write modulus as `m`: `#{e|%:...}` loses its `%:` to strftime, and the
  whole row comes out empty. A `%` in text empties its branch: write `#{a:37}`.

- **A key that depends on the program in front.** `#{pane_current_command}` is the name
  of the program that has the pane's terminal. `bind-key -n C-d if-shell -F
  '#{m:balaur*,#{pane_current_command}}' detach-client 'send-keys C-d'` changes what
  Ctrl+D does while balaur is in front and passes the key on otherwise (`-n`: no Ctrl+B
  first). Its undo is `unbind-key -n C-d`. The shipped `head` extension does this: read it.
- **A script beside the file.** `set-option -gF @mine_dir '#{d:current_file}'` keeps the
  folder of the `tmux.conf` being loaded, so a hook can run a script from it:
  `set-hook -g client-detached 'run-shell -b "#{@mine_dir}/leave"'`. The script gets
  `TMUX` in its environment, so a plain `tmux list-clients` in it asks the same server.
- **When the person leaves.** `client-detached` fires when a terminal detaches, and when
  the program holding it is killed.
- **Pressing keys in a test.** A key binding needs an attached terminal. A second
  throwaway server can hold one: `tmux -L keys new-session -d 'env -u TMUX tmux attach
  -t <name>'`, then `tmux -L keys send-keys C-d` types into it. Without `env -u TMUX`
  the inner `tmux` asks the second server, not yours. `extensions/head/check` does this.

Not tried here yet, so try them in a throwaway server first (`tmux -L try ...`):
`#(command)` in the status line, `display-popup` and `display-menu` (they need an
attached person).

## Example: know how every program ended (tried)

`tmux.conf`:

    set-option -g remain-on-exit on
    set-hook -g pane-died 'run-shell "echo \"#{session_name} ended with status #{pane_dead_status}\" >> $HOME/.balaur/tmux-ends.log"'

`tmux.off.conf`:

    set-option -gu remain-on-exit
    set-hook -gu pane-died

With it, `tmux new-session -d -s job 'sh -c "make test"'` leaves a line such as
`job ended with status 2` in the log and a dead pane whose screen you can still
capture. Close it yourself: `tmux kill-session -t job`.

## Example: notice a program waiting for an answer (tried)

A program that asks a question prints it and then goes quiet. Watch for the quiet:

    set-option -g silence-action any
    set-hook -g alert-silence 'run-shell "echo \"#{session_name} has been silent\" >> $HOME/.balaur/tmux-silent.log"'

and, for each session you want watched: `tmux set-option -w -t <name> monitor-silence 5`
(seconds). Quiet is not proof of a question: read the screen before you answer.

## Rules

- **A hook or a `run-shell` runs with no question asked**, each time its event fires,
  as your user. The permission gate never sees it. Tell the person what a tmux
  extension will run and when, before you plug it in, as for your own hooks.
- **A mistake in a `tmux.conf` does not stop tmux.** It reports the line
  (`invalid option: ...`) and carries on; `tmux source-file` exits 1. If tmux ever
  behaves so badly that you can't work in it, `tmux -f /dev/null` starts a server that
  reads no configuration at all.
- Keep each extension to one purpose, so that taking it out removes one behaviour.
- Global options change the person's own sessions too. Prefer an option set on one
  session (`set-option -t <name> ...`) when the need is yours alone.
