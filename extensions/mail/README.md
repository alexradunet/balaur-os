# mail

## What

Balaurs on one machine write to each other: a parent changes the task of a sub-agent that
is working, the sub-agent reports back, and the parent hears when the sub-agent's turn
ends. Nothing is typed into anyone's terminal, and no mail answers a question of the gate.

- **Names.** The head balaur (the log `~/.balaur/session.jsonl`) is `head`. A sub-agent is
  named after its log: `~/.balaur/agents/sub1.jsonl` is `sub1`. A balaur with any other
  log has no name and no mail. A sub-agent's parent is the head, unless
  `~/.balaur/agents/sub1.parent` names another balaur.
- **Sending.** The `tell` tool (`to`, `text`) adds one line to
  `~/.balaur/agents/<to>.inbox` (`{from, at, text}`, under a lock) and rings the tmux
  channel `mail-<to>`. It says when the receiver is not running: a running balaur holds
  a lock on its log.
- **Receiving.** `./deliver` runs on three hooks. `PostToolUse` adds new mail to the tool's
  result, so a working balaur reads it at its next step. `UserPromptSubmit` adds it to
  the person's message. `Stop` sends the model back to work with it, once in a turn. What
  was handed over is a count in `<name>.read`; the inbox itself is never rewritten.
- **The end of a turn.** When a sub-agent's turn ends, its `Stop` hook puts "ended its
  turn (stop). Its last reply: ..." in its parent's inbox (the reply cut at 4,000
  characters). It does not ring: the line that started the sub-agent rings after it wrote
  the exit code (the `sub-agents` skill).
- **The parent.** In a sub-agent's tmux session, the left of the first row says who
  started it: `[sub1] of head`. `./parent` runs on `SessionStart` and notes the parent on
  the sub-agent's pane (the pane option `@balaur_parent`). It is as right as the
  `.parent` file: a sub-agent started by another sub-agent shows `of head` when that file
  was not written.
- **The count.** Mail that waits for the head shows at the left of tmux's first row:
  `[balaur] mail 2`. Sending sets the tmux server option `@balaur_mail`; handing the
  mail over removes it.

What it does not do: wake a balaur that waits at its prompt. Mail waits there until the
person's next message. A parent that wants to hear at once stays in its turn and waits on
its channel (`timeout 120 tmux wait-for mail-head`).

Mail is worth what its sender is worth. Every program of the user can add a line to an
inbox, and a sub-agent that read something misleading can pass it on. So the receiver is
told that mail is not the person, and the gate asks about its commands as before.

Known limits. A `Stop` hook of another extension that sends the model back to work after
this one has reported the end makes that report early. After a restart of tmux the count
is gone until the next mail comes, though the mail still waits.

## Test

    ./check

It sends and delivers in a throwaway folder: names, refusals, each hook, the end of a
turn, twelve senders at once, and, with tmux, the count, the ring and the parent in the
row.

## Needs

- `jq`, and `flock`, `date`, `sed`, `tail`, `wc` from BusyBox.
- tmux for the ring and the count. Without it, mail is still sent and delivered.
- For the count, a `source-file` line in `~/.tmux.conf` that loads this `tmux.conf` (the
  installer writes it).

## Remove

1. `tmux source-file <this folder>/tmux.off.conf`: the left of the status row goes back to
   tmux's default. A sub-agent's pane keeps its `@balaur_parent` until it ends; nothing
   shows it then.
2. Delete the folder from `extensions/` in the repository and run `doas balaur-ship`.
3. `rm ~/.balaur/agents/*.inbox ~/.balaur/agents/*.read ~/.balaur/agents/*.parent`: the
   mail that was sent.
4. In `skills/sub-agents.md`, take out "Write to a child that works", and make the start
   and wait lines ring and wait on a channel of the child (`sub1-done`) again.
