description: How to write a balaur extension (a new tool, hooks, prompt text, or a renderer that draws the chat), try it, switch it on and off, and remove it. Load it before creating or changing one.

# Writing a balaur extension

Every capability beyond the `sh` tool is an extension: a folder. Yours live in
`~/.balaur/extensions/<name>/`. The ones shipped with the system live in
`/usr/local/share/balaur/extensions/`, which belongs to root, and a folder of yours with
the same name is ignored. balaur rescans both before each request, so an extension is
live on the next request after its folder appears, and gone when the folder goes. No
restart is needed.

Shell with `jq` is enough for most extensions. For one that handles structured data,
needs exact quoting, or will grow, write it in Rust: load the `rust-extensions` skill.

## The life of an extension: a folder is the plug

Build and try an extension in `~/.balaur/extensions.off/<name>/`, which balaur does not
scan. Moving a finished folder is one step, so balaur never sees a half-written one.

| Step | How |
| --- | --- |
| Write | `mkdir -p ~/.balaur/extensions.off/<name>` and work there |
| Try | Run it by hand with a sample input, then `./check` (below) |
| Plug in | `mkdir -p ~/.balaur/extensions && mv ~/.balaur/extensions.off/<name> ~/.balaur/extensions/` (without the folder, `mv` would rename yours to `extensions`) |
| Switch off | `mv ~/.balaur/extensions/<name> ~/.balaur/extensions.off/` |
| Change | Switch it off, change it, try it, plug it in again |
| Plug out | Do what its README says under "Remove", then `rm -r` the folder |

Keep three small files in every extension besides its parts:

- `README.md` with four headings. **What** it does. **Test**: the command that proves it
  works. **Needs**: every package, file or service outside the folder that it relies on.
  **Remove**: how to undo each of those. Write "Needs" and "Remove" when you add the
  thing, not later: nothing else records them.
- `check`, an executable script that exits 0 when the extension works (it feeds a sample
  input to the tool or the hook and compares the answer). Run it before every plug in.
- Nothing else that is not part of it. Never put a build folder (`target/`) inside
  `~/.balaur/extensions/`.

`~/.balaur` is a git repository of its own (set it up once: `cd ~/.balaur && git init &&
printf 'session*.jsonl\nbin/\n' > .gitignore`). Commit after each plug in
and plug out: the history is the record of what you added to yourself, and `git revert`
brings an older version back.

If git answers `Author identity unknown`, ask the person which name and email to commit
with, then set them once for every repository: `git config --global user.name "<name>"`
and `git config --global user.email "<email>"`. Never copy them from earlier commits.

## A tool: `tool.json` and an executable `run`

```json
{
  "name": "word_count",
  "description": "Count the words in a file. Call it when the person asks how long a text is.",
  "parameters": {
    "type": "object",
    "properties": { "path": { "type": "string", "description": "The file to count." } },
    "required": ["path"]
  },
  "timeout": 30
}
```

- `name` is 1 to 64 letters, digits, `_` or `-`, and no other tool's name (`sh` is
  taken). A tool that breaks one of these rules is left out, with a note on the console.
- Describe the tool as you would to a new colleague: what it does, *when* to call it,
  what it returns. Name each input so that it can't be misread.
- `parameters` is a JSON Schema for the input, the same field Chat Completions uses.
- `run` gets the tool input as one JSON object on stdin, runs in the session's working
  folder, and prints its result on stdout. Exit 0 is success. Any other exit marks the
  result as an error: the model then gets stderr and `[exit N]` too. On success stderr is
  dropped, so a tool can log there. Only the last 30,000 characters of a result are kept:
  print little, and make an error say how to fix the call.
- `timeout` is in seconds (default 120, at most 1800).
- `run` sees `BALAUR_EXT_DIR` (the extension's folder) and `BALAUR_SESSION` (the
  session's JSONL log).
- `run` must be executable (`chmod +x run`). Read the input with `jq` (installed):
  `path=$(jq -r .path)`.
- A tool is one process per call. It can't keep anything running between calls: what it
  leaves behind is stopped two seconds after it exits. For something that must keep
  running, see "A program that keeps running" in the `rust-extensions` skill.

## Hooks: `hooks.json`

```json
{
  "hooks": {
    "PreToolUse": [
      { "matcher": "sh", "hooks": [{ "type": "command", "command": "./check-call", "timeout": 10 }] }
    ]
  }
}
```

Events: `SessionStart`, `UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `Stop`, `ModelChange`,
`Notification`.
`matcher` (tool events only) is a tool name, names joined by `|`, or `*`; it is compared
as text, not as a pattern. The command runs with `sh -c` inside the extension's folder
and sees `BALAUR_EXT_DIR`. `timeout` is in seconds (default 30, at most 600).

The event arrives as one JSON object on stdin. Every event has `hook_event_name`,
`balaur_version`, `session_id` and `transcript_path` (both are the path of the session's
JSONL log), `cwd`, and the model that answers: `model`, `provider` (the name of its profile),
`context_tokens` (what the server read for the last request, so how full the context is;
null until a reply said it, and again after `/new`, `/resume` and a compaction) and
`context_window` (null when the provider's file gives none). Tool events add `tool_name`, `tool_input`, `tool_use_id` and
`extension` (`{name, dir}` of the tool's owner, or null for `sh`); `PostToolUse` adds
`tool_response` (`{content, is_error}`) and also runs for a call that was refused, with
the refusal as its content; `UserPromptSubmit` adds `prompt`; `SessionStart` adds
`source` (`startup` or `resume`); `Stop` adds `stop_hook_active` and `reason`. `Stop` runs
at every end of a turn, and `reason` says which: `stop` (the model finished), `error` (the
request failed), `not_sent` (a hook kept the prompt back), or why a reply stopped early
(`length`, say). So what a `UserPromptSubmit` hook switches on, a `Stop` hook switches off.
`SessionStart` runs when balaur starts and for each conversation the person comes into
(`/new`: `startup`; `/resume`: `resume`). `ModelChange` runs when the person changed the
model with `/model`, with the new `model` and `provider`; it adds nothing else.
`Notification` runs when balaur asks the person about a call, just before the question
(`notification_type` is `permission_prompt`, and `message` is the question), and again
when they have answered, yes or no (`permission_answered`). It is there so that an
extension can show that balaur waits: `hints` marks balaur's tmux pane with it. Nothing
its hooks print or answer is read, and exit 2 stops nothing: the answer is the person's.
The question waits for these hooks, so keep one short. In yolo nobody is asked, and it
does not run.

Answer by exit code and, optionally, one JSON object on stdout:

- exit 0, no output: no opinion.
- exit 0 with JSON:
  - `{"hookSpecificOutput": {"permissionDecision": "allow" | "deny" | "ask",
    "permissionDecisionReason": "...", "updatedInput": {...}}}` (PreToolUse).
    When hooks disagree, deny beats ask beats allow. If no hook decides, the person is
    asked. `updatedInput` replaces the tool's input; when several hooks send one, the
    last wins. A call whose input was replaced is never run on "allow": the person is
    shown the new input and asked.
  - `{"hookSpecificOutput": {"additionalContext": "..."}}`: text for the model. From a
    tool event it is added to that tool's result; from `SessionStart`, `Stop` and
    `ModelChange` it is added to the person's next message; from `UserPromptSubmit`, to that message.
  - `{"decision": "block", "reason": "..."}`: for PreToolUse the call is refused; for
    UserPromptSubmit the prompt is not sent; for PostToolUse the reason replaces the
    result; for Stop the model keeps working with the reason as its next instruction (at
    most three times in a row, and only when the turn's `reason` is `stop`).
- exit 0 with plain text: for `SessionStart` and `UserPromptSubmit` it is context for the
  model; for the other events it is ignored.
- exit 2: block, with stderr as the reason.
- any other exit, or a timeout: reported on the console and ignored, except in
  PreToolUse, where a failing or timed-out hook refuses the call. Safety fails closed.

The shape is the one Claude Code and Codex use, so many of their hook scripts work
unchanged. Four things differ here: the default timeout is 30 seconds, a matcher is
plain text and not a pattern, there is no `defer` decision, and a failing PreToolUse
hook refuses the call where theirs lets it through. The `permission_answered` notice is
balaur's own.

## Prompt text: `prompt.md`

Added to balaur's instructions under a heading naming the extension. Keep it to a
few lines; put longer guidance in a skill instead.

## A renderer: an executable `render`

A renderer draws what you and your tools produce, in place of balaur's plain drawing. The
shipped one is `look`: it styles Markdown, and its colours and marks are settings in
`look.conf`. To change how the chat looks, copy `look` under another name and change the
copy; its `README.md` has the steps. Write a new one only when a copy can't do it.

- **Which one draws.** The last extension found that has an executable `render`: yours come
  after the shipped ones, in the order of their names. Only one draws at a time.
- **When it runs.** balaur starts `render` in the extension's folder once for each piece: one
  reply, one tool call, one result. The piece arrives on stdin as events, one JSON object on
  each line, and stdin ends when the piece ends. balaur waits for `render` to exit before it
  draws anything else. `render` sees `BALAUR_EXT_DIR`.
- **A conversation shown again.** When balaur starts with a conversation, and after `/resume`,
  it shows the conversation again in one run of `render`: all its events, then the end of
  stdin. There each `user`, `call` and `result` event is a whole piece, also when two of a
  kind follow each other, and each reply is one `text` event that ends its line. Your
  reasoning is not sent again, and `is_error` is always false: the log does not hold it.

| Event | What it is |
| --- | --- |
| `{"type":"thinking","text":"..."}` | Your reasoning, piece by piece as it streams. A piece can end anywhere, also inside a line |
| `{"type":"text","text":"..."}` | Your reply, piece by piece in the same way |
| `{"type":"call","name":"sh","text":"..."}` | A tool call that runs without a question: the command of `sh`, or the input of another tool as JSON |
| `{"type":"result","name":"sh","text":"...","is_error":false}` | What a tool returned, whole |
| `{"type":"user","text":"..."}` | What the person typed, whole. Only in a conversation shown again: a line typed now is already on the screen |

- **What it may draw.** What `render` prints is shown as it comes. Styles and the 16 colours
  pass (`ESC [ ... m` with 0 to 4, 7, 22 to 24, 27, 30 to 37, 39, 40 to 47, 49, 90 to 97, 100
  to 107). Every other escape code and control character is shown as `?` and text, as in
  plain drawing. So a renderer cannot move the cursor or go back: style a line when it is
  whole, and print it. After `render` exits, balaur ends its last line and resets the
  colours.
- **What it never gets.** A call the person is asked about or that is refused, the question
  itself, balaur's own notes in `[...]`, and the prompt. balaur draws those. (A conversation
  shown again holds every past call: nothing runs there, and nothing is asked.) The text in an
  event has its control characters already made harmless (`?`).
- **When it fails.** If `render` cannot start, exits with an error, or has not exited 10
  seconds after its input ended, balaur says so once, draws that piece plainly (a conversation
  shown again: all of it), and leaves
  the renderer out until its folder is taken out and plugged in again (the way to change
  an extension, above). Printing nothing is not a failure: a
  renderer may hide a piece. stderr is dropped.
- **Where it runs.** Only when balaur's output is a terminal.
- **Later kinds of events.** Draw the `text` of an event whose `type` you do not know as
  plain text.

Try it by hand, with the pieces cut where a line is not whole:

    printf '%s\n' '{"type":"text","text":"# Title\nSome **bo"}' '{"type":"text","text":"ld** text.\n"}' | ./render

A renderer that keeps state between pieces has to keep it in a file: each piece is a new
process.

## Skills

A skill is a markdown file in `~/.balaur/skills/<name>.md` whose first line is
`description: ...`. The `skill` tool lists and loads them. A shipped skill keeps its
name: one of yours with the same name is not listed.

## What runs without asking, and the way out

The permission gate asks the person about every call of a *tool* you wrote. It does not
ask about your hooks, your `prompt.md` or your `render`: those run, or are read, as soon
as the folder is in `~/.balaur/extensions/`. So:

- Tell the person, in words, what a new hook does and when it runs, before you plug it in.
  The same goes for a renderer: from then on it draws what they read.
- Do not write a `PreToolUse` hook with the matcher `*` or `sh` unless the person asked
  for a rule on commands. Such a hook is asked about every command; if it breaks (a
  missing file, a typo, a failed build), it refuses every command, including the one
  that would remove it.
- If that happens, you cannot fix it from inside. Tell the person the way out: quit
  balaur with Ctrl+B then Q (Ctrl+D only leaves it running), log in on tty2, start
  `balaur --safe` (it leaves out `~/.balaur/extensions`), and move the folder to
  `~/.balaur/extensions.off/`. While the head balaur runs, and it starts at boot,
  `balaur --safe` answers that the session is in use by another balaur:
  `tmux kill-session -t balaur` stops the head from any shell.

## Before you plug it in

1. Run the tool or hook by hand with a sample input:
   `echo '{"path":"README.md"}' | ./run`
2. Check the JSON files parse: `jq . tool.json`.
3. Run `./check`, and write the README's four headings.
