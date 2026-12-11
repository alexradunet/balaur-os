description: How to change balaur's own core (~/balaur-os/balaur/src): find the code, agree a lean plan with the person, edit, test, rebuild, restart and roll back. Load it before any change to the core.

# Changing balaur's core

The core is small on purpose. A new capability is an extension (the `extensions` skill).
Change the core only when no extension can reach the thing: the wire protocol, the agent
loop, the session log, the input line. How the chat looks is not core: a renderer draws it
(the `extensions` skill, "A renderer"; the shipped one is `look`). Then also tell the person
whether a small hook in the core would let an extension do the rest next time.

## Where things are

| File in `~/balaur-os/balaur/src` | What it holds | Look here for |
| --- | --- | --- |
| `main.rs` | Start-up, arguments, environment, wiring the parts together | A new flag or setting at start |
| `agent.rs` | The loop: send, show the reply as it streams (through the renderer, or plainly with `show`), run tools through the hooks, ask the person | What a turn prints without a renderer, the question, balaur's notes |
| `chat.rs` | Chat Completions: the request, `prepare` (which fields go back to which server), the stream parser | A server refuses a request, or sends a field balaur mishandles |
| `console.rs` | Reading what the person types, cleaning text before it is printed (`clean`, and `Styled` for a renderer's output), lending the terminal to a command | The input line, escape codes, colours |
| `session.rs` | The JSONL session log and resuming it | What is stored, history |
| `provider.rs` | Provider profiles: URL, model, where the key is | Provider settings |
| `setup.rs` | The first-run questions | The first-run flow |
| `tools.rs` | The `sh` tool, the process runner, and the runner for the person's `$` commands | How commands run, timeouts |
| `tmux.rs` | Reading back from tmux what a `$` command left on the screen | What you are told about the person's own commands |
| `ext.rs` | Extensions: scanning, tools, hooks | The extension contract |
| `render.rs` | Running an extension's renderer: the events it gets, waiting for it, stopping it | The renderer contract |
| `system.md` | Your instructions, compiled into the binary | What you are told at start |

Find before you read. List a file's functions, then read only the lines around the one
you need:

    grep -n 'fn \|^pub \|^const ' ~/balaur-os/balaur/src/agent.rs
    sed -n 280,330p ~/balaur-os/balaur/src/agent.rs

Read only the PLAN.md section the change touches: `grep -n '^##' ~/balaur-os/PLAN.md`,
then `sed -n` that range. Each file starts with a `//!` comment that says what it is for.

## Steps

1. **Plan the lean version, and ask.** Tell the person, in a few lines: the smallest
   change that gives what they asked for; a `Cut:` list of what you leave out (offer each
   one later); the files you will change; the test you will add. Wait for their yes. When
   "hide the thinking and render markdown" was still a core change, the lean version was
   thinking off plus bold headings, code and lists; tables and links were cut. (Today that
   request is a setting in a copy of `look`, and no core change.)
2. **Start from a known state.** `git -C ~/balaur-os status --short`. Commit the
   current state before you start, as PLAN.md's change loop says, so your change is one
   step that `git revert` can undo.
3. **Edit with the `edit` tool**, one call for each place you change. Copy the old text
   from what you just read. Write a new file with the `write` tool. Do
   not write diffs for `patch`, and do not rebuild a file from `sed` line ranges.
4. **Test.** Add a test for the new behaviour in the file's `#[cfg(test)] mod tests`,
   then run them all:

       cd ~/balaur-os && ./check 2>&1 | tail -30

5. **Commit** one logical change, with a message as AGENTS.md's "Commits" section says.
   If git answers `Author identity unknown`, ask the person for a name and email and set
   them with `git config --global` (the `extensions` skill shows how). Never copy them
   from earlier commits.
6. **Rebuild:** `balaur --rebuild`. It builds beside the running binary and switches
   only if the new one starts. The old one stays as `balaur --previous`.
7. **Restart.** You keep running the old build until the person restarts you. Ctrl+D
   only leaves, and you keep running: they quit you with Ctrl+B then Q (on tty1 and the
   serial console that logs them out) and log in again, or type `balaur`. The new build
   starts with the same conversation. Tell them so, and what to try first.
8. **If the new build misbehaves,** the person starts `balaur --previous` *(not tried)*,
   and you `git revert` the commit, then rebuild.
