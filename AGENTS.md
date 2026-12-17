# AGENTS.md — guidance for working on this repo

This repo holds the full configuration of a Fedora machine, built from a minimal install.
The target is a terminal-only desktop/server: kmscon console → tmux → small CLI tools.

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
6. **Consistency.** One coherent terminal UI/UX across tools: the same colours and font, similar
   keybindings (prefix, vi/emacs style), mouse behaviour and naming. A change to one tool should
   fit the others.

## Practical rules

- Prefer Fedora packages (`dnf`). Add every package to `packages.txt`.
- User configs live in this repo and are symlinked by `install.sh`. System configs under `etc/`
  are copied to `/etc` with sudo.
- `install.sh` must stay idempotent and safe to re-run.
- Verify claims about what a tool supports, from its man page, terminfo or binary, before relying on them.
  Note known limits in comments (e.g. kmscon: no ligatures, no OSC 52, no colour emoji).
- Keep comments short and explain *why*, not what.
