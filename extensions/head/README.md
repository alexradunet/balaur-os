# head

## What

The head balaur is a standing part of the system: it starts at boot
(`/etc/local.d/balaur.start`, written by the installer) and runs in the tmux session
`balaur` until you stop it. This extension is the part of that which lives in tmux:

- **Ctrl+D leaves.** In the session `balaur`, while balaur itself has the terminal, Ctrl+D
  detaches your terminal, which logs you out on tty1, and balaur keeps running. The next
  login comes back to the same conversation. In a `$` shell, in a command that is running
  and in every other session, Ctrl+D stays Ctrl+D: tmux knows which program has the
  terminal (`#{pane_current_command}`), and the key is passed on unless that program is
  balaur. Ctrl+B then D still detaches from anywhere.
- **Ctrl+B then Q quits balaur.** It sends the real Ctrl+D to the program in front. At
  balaur's prompt that ends balaur, and its session with it; the next `balaur` starts a
  new head, with the same conversation. This is the way to restart balaur after
  `balaur --rebuild`.
- **Leaving ends yolo.** Each time a terminal detaches, tmux runs `./leave`. When no
  terminal is attached to the tmux server any more, it removes the yolo rule
  (`doas -n`, which never asks: without the rule it fails and nothing happens) and
  commits that in `/etc`. balaur looks for the rule before it runs a call unasked, so its
  questions are back at once; it says `[yolo off: its rule is gone ...]` at your next
  line. Without this, a head that never quits would keep root without a password while
  nobody is there.

Outside tmux none of this applies: Ctrl+D quits balaur, and quitting ends yolo, as before.

`./leave` is run by tmux, not by balaur: the permission gate never sees it. It runs one
command, the removal of `/etc/doas.d/balaur-yolo.conf`, and only when nobody is attached.
A terminal that is closed or a connection that drops counts as leaving. A terminal that
moves to another session of the same tmux server does not.

## Test

    ./check

It starts two throwaway tmux servers; the second holds terminals attached to the first,
so the keys it sends are keys a person types. With a stand-in for balaur and one for doas
it checks: Ctrl+D detaches and balaur stays; with a shell in front, and in another
session, Ctrl+D reaches the program; yolo is not touched while a terminal is attached;
the last terminal to leave makes `./leave` ask doas to remove the rule; Ctrl+B then Q ends
balaur; `tmux.off.conf` undoes the keys, the hook and the option. It prints `ok`.

## Needs

- tmux and bash (in the base); the check uses bash to give its stand-in the name `balaur`.
- The `source-file` lines in `~/.tmux.conf` that load each extension's `tmux.conf`
  (the installer writes them).
- For "leaving ends yolo": a balaur whose core follows the rule (`yolo_holds` in
  `balaur/src/agent.rs`). An older build goes on believing yolo is on: it runs calls
  unasked, and `doas` asks for the password again.

## Remove

1. `tmux source-file <this folder>/tmux.off.conf`: Ctrl+D is Ctrl+D again everywhere, so
   it quits balaur; Ctrl+B then Q is unbound; the hook is gone, and yolo ends only with
   `/yolo off` or when balaur quits.
2. Delete the folder from `extensions/` in the repository and run `doas balaur-ship`.
3. The status row of the `hints` extension still names both keys: change its `tmux.conf`
   in the same step.
