description: How to run a program that keeps running or needs keystrokes (a REPL, an editor, a long build, a remote shell, another agent) in a tmux session, read its screen, and let the person watch or take over. Load it when `sh` alone is not enough.

# Terminals: programs that keep running

The `sh` tool runs one command and ends: nothing it starts survives the call. For a
program that must stay alive between calls, or that wants keys typed into it, use
**tmux** (installed). tmux is a small server that owns terminals; each of your `sh`
calls is a short command to that server, and the terminals live on between calls and
across a restart of balaur.

Use it when you need it, not by default. One exact command with an exit code is always
better done with plain `sh`.

## The five commands

    tmux new-session -d -s build -x 200 -y 50          # a new terminal named "build", in the background
    tmux send-keys -t build 'cargo build --release' Enter
    tmux capture-pane -p -t build                      # what is on its screen now
    tmux list-sessions                                 # what is running
    tmux kill-session -t build                         # close it

- Give each session a short name that says what it is for (`-s`), and use that name
  with `-t` afterwards. One session per task.
- `new-session` takes a command to run in place of a shell:
  `tmux new-session -d -s py python3`. The session ends when that program does.
- `send-keys` types text; `Enter`, `C-c` (Ctrl+C), `C-d`, `Escape`, `Up` are keys.
  Send text and keys as separate arguments: `'print(1)' Enter`.
- `capture-pane -p` prints the visible screen. Add `-S -200` to include the 200 lines
  above it. A full-screen program shows only its current screen.

## Knowing when a command has finished

A terminal has no exit code to wait for. Two ways that work:

- **A signal from the shell.** Append a marker that tmux can wait on, then wait for it
  with the `sh` tool's own timeout:

      tmux send-keys -t build 'cargo build --release; tmux wait-for -S build-done' Enter
      tmux wait-for build-done && tmux capture-pane -p -t build -S -40

  Call the second line with a `timeout` long enough for the job. If it times out, the
  job is still running in the session; look again later.
- **Looking.** For a program with no shell around it (a REPL, an editor), capture the
  screen and read it. Send one thing at a time and look before sending the next.
- **Asking how long it has been quiet.** `tmux display-message -p -t build
  '#{window_activity}'` prints when the window last produced output, in seconds since
  1970; compare it with `date +%s`. A program that printed a question and has been
  quiet since is probably waiting for an answer.

To keep a finished program's screen and read its exit status, or to have tmux tell
you when a program ends or goes quiet, load the `tmux-extensions` skill.

## You run inside tmux yourself

You are the head balaur, in the tmux session `balaur`. The login on tty1 and the serial
console starts you there, and the person's `balaur` on any other terminal joins you
there. Your sessions are on the same tmux server. So:

- Never run `tmux kill-server`, and never kill the session `balaur`: either ends you
  and logs the person out.
- Options you set with `-g` change the person's screen too (the `tmux-extensions`
  skill).

## The person can watch, and take over

Tell the person the session's name when you start one. It also shows at the right of
their top status row (`sessions: build`). Inside the session `balaur`, they switch to
it with Ctrl+B then S (pick it from the list), and come back to you with Ctrl+B then
B. From another console (Alt+F2 on the machine, or SSH), they can:

    tmux attach -t build        # join it; Ctrl+B then D leaves it running
    tmux attach -r -t build     # watch only

This is the way to do anything that needs **their** hands: a password, a login, a
confirmation. Never type a password or a key with `send-keys`. If a program in a
session asks for one (`doas` does, in the session's own terminal), say so and ask the
person to attach and type it.

## Rules

- What you type into a session is not seen by the permission gate: it reads the
  `tmux` command, not what the keys do once they arrive. So the rules for commands
  apply to you directly here. Ask the person, in words, before sending anything you
  would have to ask about as a plain command: installs, root, deleting outside the
  home folder, changes to your own core.
- Close what you opened: `tmux kill-session -t <name>` when the task is done, and
  `tmux list-sessions` before you say you are finished.
- A session keeps the environment and the folder it was started with. Start it where
  the work is: `tmux new-session -d -s build -c ~/project`.
- For a service that should run all the time, a tmux session is the wrong tool: see
  "A program that keeps running" in the `rust-extensions` skill.
