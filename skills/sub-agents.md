description: How to hand a task to a sub-agent: another balaur with a fresh context and its own session log, run in a tmux session, whose final answer you read from a file. Load it when a task is worth a second context, or the person asks for a sub-agent.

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
    tmux new-session -d -s sub1 "balaur --session ~/.balaur/agents/sub1.jsonl --task 'How many entries does /etc/apk hold? Answer with the number only.'; echo \$? > ~/.balaur/agents/sub1.exit; tmux wait-for -S sub1-done"

Then wait in steps of at most two minutes, so you notice a question:

    timeout 120 tmux wait-for sub1-done; a=~/.balaur/agents/sub1
    if [ -e $a.exit ]; then cat $a.exit $a.answer
    elif tmux capture-pane -p -J -t sub1 | grep -q '\[y/N\]'; then echo asking
    else echo working; fi

- `--session FILE` gives the child its own log; `--task TEXT` runs one task and exits.
  The answer is `sub1.answer` beside `sub1.jsonl`. The exit code is 0 when the model
  finished. It is 1 on an error (the server could not be reached, say) and when the reply
  stopped early (`length`): no answer file is written then, and one left by an earlier
  task of that name is not this task's.
- `working`: run the wait again. `asking`: see below. The `.exit` file is the sign that
  the child is done: `timeout` ends the wait with exit 0 either way.
- Keep `-J`: it joins lines the pane wrapped. Without it, `[y/N]` can be split across two
  lines and the check misses the question.
- Write the task so it stands alone: the child knows nothing of your conversation. Say
  what to look at, what to leave unchanged, and the form of the answer.
- The gate reads your `tmux new-session` line too. If the task names a command it asks
  about (`apk add nmap`), the person is asked once for your call and once for the
  child's. Describe such a command in words in the task to spare the first question.
- Read the child's work in `sub1.jsonl` only when the answer is not enough.
- A second task for the same child: run `balaur --session` with the same file again. It
  resumes that log. Use a new name for a new task.

## The child's questions are the person's

The child asks the person before a command the gate does not allow, on its own screen,
the tmux session. When the check says `asking`, end your turn and tell the person in
words: "sub1 is asking you something: press Ctrl+B then S, choose sub1 and answer it,
then Ctrl+B then B to come back and tell me." (From another console it is `tmux attach
-t sub1`, and Ctrl+B then D to leave.) Never answer the child's question with `send-keys`: that would
be you approving your own command. When the person is back, wait again.

## Stop one, clean up

    tmux kill-session -t sub1                        # stops the child
    rm ~/.balaur/agents/sub1.*                       # its log, answer and exit code

The child's log holds everything it read: remove it when the answer is used, unless the
person wants it kept.

Several at once: start each with its own name (`sub1`, `sub2`) in one `sh` call, then
wait for each in turn with the steps above. Tried with two.

Names are shared by every balaur on the machine: tmux sessions and the files in
`~/.balaur/agents`. Pick a name `tmux has-session -t NAME` says is free. When a child may
start a sub-agent of its own, give it that name in the task ("use session name sub2 and
the files ~/.balaur/agents/sub2.*"), and tell it to leave those files for you. Tried with
one child that started one of its own.
