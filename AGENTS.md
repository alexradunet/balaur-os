# AGENTS.md — guidance for working on this repo

This repo holds the full configuration of a Fedora machine, built from a minimal install.
The target is a terminal-only desktop/server: kmscon console → tmux → small CLI tools.
**Terminal only means no GUI at all:** no Wayland or X, no compositor (cage), no graphical browser.
The aim is to get the most out of the terminal alone.

## Principles

1. **Pareto first (80/20).** If ~80% of the value comes from ~20% of the effort, or from what is
   already installed, do that and stop. Don't chase the last 20% unless it's asked for.
2. **Use what we already have.** Prefer configuring an installed tool over adding a new one.
3. **Few moving parts.** Every package, daemon, script or config file must earn its place.
   Fewer layers beat clever layers.
4. **Small, focused UNIX software.** One tool, one job, plain text config, composes via pipes.
   Avoid frameworks, plugin managers and all-in-one suites.
5. **Modern and stable can replace old.** Consider a newer tool when it is stable, packaged in
   Fedora, and *removes* parts or simplifies the setup. Novelty alone isn't a reason.
6. **Terminal only.** Everything runs as text in kmscon and tmux, and works the same over SSH. Don't add a
   GUI app, a display server or a "full-screen escape hatch". When something seems to need one, find the
   terminal way (a TUI, a CLI, text rendering of images and video), or name the gap and leave it.
   Graphics go only as far as kmscon goes: truecolor and Unicode block/braille glyphs, no sixel or kitty.
7. **Consistency.** One coherent terminal UI/UX across tools: the same colours and font, similar
   keybindings (prefix, vi/emacs style), mouse behaviour and naming. A change to one tool should
   fit the others.

## Practical rules

- Prefer Fedora packages (`dnf`). Add every package to `packages.txt`.
- User configs live in this repo and are symlinked by `install.sh`. System configs under `etc/`
  are copied to `/etc` with sudo.
- `install.sh` must stay idempotent and safe to re-run.
- Verify claims about what a tool supports, from its man page, terminfo or binary, before relying on them.
  Note known limits in comments (e.g. kmscon: no ligatures, no OSC 52, no colour emoji, no sixel/kitty).
- Not in Fedora: install it from `install.sh` at a pinned version (and checksum for downloads), as with
  barec and Chawan, never by hand into `/usr/local`.
- Keys: before adding or changing a key binding, or adding a tool that takes keys, follow
  `barec/skills/keybindings/SKILL.md` (who owns which key, where hidden defaults move, the check).
- Keep comments short and explain *why*, not what.

## On balaur: barec, the system agent

If you run on balaur itself (`~/.config/barec/AGENTS.md` is a link into this repo), the machine has its own
agent, **barec**: a headless one-shot is `barec -p TASK` (`barec/AGENTS.md`, `barec/skills/` and the README's
"System agent" section are what it knows). Use it and its tools instead of guessing at the system:

- **State:** `balaur-status` (no model, ~1 s): failed units, errors, model health, updates, drift between this
  repo and the system. Run it before and after applying a change with `./install.sh`.
- **Ask barec:** for a second opinion on the machine, or for a task that should be done the way balaur does it.
  Run it in its own scratch folder, so `-c` and the session list don't mix with triage runs in `~`:
  `cd "$(mktemp -d)" && barec --json -p "TASK" > run.jsonl`. The reply is the `result` event's `summary`
  (without `--json`, stdout); exit 0 done, 1 error, 2 stopped at a limit, 75 session busy. Continue with
  `barec --resume ID -p "..."` (ID from the `session` event). The model is local and shared: a run takes
  minutes, so run it in the background, and expect it to queue behind alex's.
- **Evals:** after changing what barec is told (`barec/AGENTS.md`, `barec/skills/`, `barec/jobs/`), install,
  then give barec a task that should use the change, and check its `tool_start` events in `run.jsonl`: did it
  run `balaur-status`, read the right `SKILL.md`, go through the repo and `install.sh`, ask before what is
  hard to undo? Say "change nothing" in an eval's task unless the change is the point: barec has sudo.
- **Tests on the live system:**
  - triage: `systemd-run --user --unit=triage-test -p Type=oneshot false`, then wait for
    `barec-triage@triage-test.service.service` and read its report in `~/.local/state/balaur/inbox/`.
  - daily check: `systemctl --user start barec@check`, output in `journalctl --user -u barec@check`.
  - Clean up what a test leaves: delete its inbox report (a report, in `done/` too, holds off the next
    one for that unit for 6 hours) and run `systemctl --user reset-failed`.
- **Web:** read pages with `cha -d URL </dev/null`; to browse where alex can watch (clicks, forms, JS), drive
  the Chawan pane with `cha-pane` (`cha-pane open WORDS`, `follow N`, `click REGEX`, `type TEXT`, `read`).
- **Don't:** type into the always-on `barec` tmux session (it is alex's conversation), or stop or restart
  `llama-server` (it is barec's model, and alex's).
