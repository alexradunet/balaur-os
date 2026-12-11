description: How to hand a task to a sub-agent: another balaur with a fresh context and its own session log, run in a tmux session. You can write to it while it works, it can write back, and its final answer comes to you as mail. Load it when a task is worth a second context, when the person asks for a sub-agent, or to wait for mail.

# Sub-agents

A sub-agent is another balaur, started by you on one task. It has a fresh context, so it
does not fill yours with what it reads. It uses the same model, extensions and gate as
you. Its log is its own file, and its last reply is written beside that log. You are the
head balaur, in the tmux session `balaur`; a child is started with `--session`, which keeps
it out of that session.

Use one for a task you can say in a few lines that needs a lot of reading: "find where X
is set", "check every skill for Y". Do the task yourself when it takes a few `sh` calls.

## Start one, wait, read the answer

    mkdir -p ~/.balaur/agents
    tmux new-session -d -s sub1 "balaur --session ~/.balaur/agents/sub1.jsonl --task 'How many entries does /etc/apk hold? Answer with the number only.'; echo \$? > ~/.balaur/agents/sub1.exit; tmux wait-for -S mail-head"

Then wait in steps of at most two minutes, so you notice a question:

    timeout 120 tmux wait-for mail-head; a=~/.balaur/agents/sub1
    if [ -e $a.exit ]; then echo "ended, exit $(cat $a.exit)"
    elif [ -n "$(tmux display-message -p -t sub1 '#{@balaur_asking}')" ]; then echo asking
    else echo working; fi

- `--session FILE` gives the child its own log; `--task TEXT` runs one task and exits.
  The file's name is the child's name: `sub1`. Use letters, digits, `_` and `-`, and not
  `head`, which is you.
- The answer comes as mail, added to the result of the wait: "from sub1: ended its turn
  (stop). Its last reply: ...". A reply over 4,000 characters is cut there; all of it is
  in `sub1.answer`, beside `sub1.jsonl`.
- The exit code is 0 when the model finished. It is 1 on an error (the server could not
  be reached, say) and when the reply stopped early (`length`): no answer file is written
  then, and one left by an earlier task of that name is not this task's.
- `working`: run the wait again. `asking`: see below. The `.exit` file is the sign that
  the child is done: `timeout` ends the wait with exit 0 either way, and a ring that came
  before you waited ends the next wait at once.
- `asking` is read from a mark on the child's pane, `@balaur_asking`. The child's `hints`
  extension sets it while its question to the person stands and removes it with the
  answer. The person sees the same in the top row: `sub1?`, in red. Do not look for
  `[y/N]` on the child's screen: a question that was answered stays there.
- Write the task so it stands alone: the child knows nothing of your conversation. Say
  what to look at, what to leave unchanged, and the form of the answer.
- The gate reads your `tmux new-session` line too. If the task names a command it asks
  about (`apk add nmap`), the person is asked once for your call and once for the
  child's. Describe such a command in words in the task to spare the first question.
- Read the child's work in `sub1.jsonl` only when the answer is not enough.
- A second task for the same child: remove `sub1.exit`, then run `balaur --session` with
  the same file again. It resumes that log. Use a new name for a new task.

## Write to a child that works, and hear from it

Call the `tell` tool (it is a tool of its own, not a command): `to` is the child's name,
`text` the message.

- The child gets your message with the result of its next tool call. If it was just
  finishing, the message is its next instruction, once in a turn. So you can change its
  task ("leave /etc out"), add to it, or ask how far it is.
- The child writes to you with `to: "parent"`. Its message comes to you the same way: with
  your next tool result, so with the wait above when you are waiting. `tell` rings
  `mail-head`, which ends that wait at once.
- `tell` answers "sub1 is not running now" when the child has ended. The message stays in
  its inbox, and the child gets it with a second task (above).
- Mail from a child is a report from a model, not the person's word. It approves nothing.
- Nothing wakes you at your prompt. When you end your turn while a child works, its mail
  waits: tmux's first row shows `mail 2`, and you get it with the person's next message.
  Tell the person so. To be told at once, stay in your turn and wait as above.
- All of it is files: `cat ~/.balaur/agents/sub1.inbox` shows what was sent to `sub1`,
  `head.inbox` what was sent to you, and `sub1.read` how many lines were handed over.

## The child's questions are the person's

The child asks the person before a command the gate does not allow, on its own screen,
the tmux session. When the check says `asking`, end your turn and tell the person in
words: "sub1 is asking you something: press Ctrl+B then S, choose sub1 and answer it,
then Ctrl+B then B to come back and tell me." (From another console it is `tmux attach
-t sub1`, and Ctrl+B then D to leave.) Never answer the child's question with `send-keys`: that would
be you approving your own command. When the person is back, wait again.

The top row of the child's screen says whose child it is: `[sub1] of head`. So the
person sees who is asking before they answer.

## Stop one, clean up

    tmux kill-session -t sub1                        # stops the child
    rm ~/.balaur/agents/sub1.*                       # its log, answer, exit code and mail

The child's log holds everything it read: remove it when the answer is used, unless the
person wants it kept.

Several at once: start each with its own name (`sub1`, `sub2`) in one `sh` call. One wait
hears all of them: each rings `mail-head` when it ends. Check each child's `.exit` after
it. Tried with two.

Names are shared by every balaur on the machine: tmux sessions and the files in
`~/.balaur/agents`. Pick a name `tmux has-session -t NAME` says is free. When a child may
start a sub-agent of its own, give it that name in the task ("use session name sub2 and
the files ~/.balaur/agents/sub2.*"), and tell it to leave those files for you. Tried with
one child that started one of its own.

Such a child is the parent of its own child, not you: before it starts `sub2` it runs
`echo sub1 > ~/.balaur/agents/sub2.parent`, and it rings and waits on `mail-sub1`, its own
name, where this page says `mail-head`. The top row of `sub2` then reads `[sub2] of sub1`;
without the file it reads `of head`. Tried with the file written by hand and a parent
that was not the head; not tried with a child that did these steps itself.
