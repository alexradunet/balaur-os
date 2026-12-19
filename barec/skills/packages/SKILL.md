---
name: packages
description: Find, install, remove or explain packages with dnf5, keeping packages.txt in step. Use when a tool
  is missing, alex wants new software, or to find which package owns a file.
---
# Packages (dnf5)

- Prefer a Fedora package. Before adding one, ask whether something installed already does the job (the
  repo's principles: use what we have, one tool one job).
- Find: `dnf search WORD`, `dnf info PKG`, `dnf provides /usr/bin/NAME` (or `'*/NAME'`), `rpm -qf FILE`
  (who owns an installed file), `rpm -ql PKG`, `dnf repoquery --requires PKG`.
- Install for good: add it to `packages.txt` under a comment that says why, then `./install.sh` (apply-change
  skill). A one-off `sudo dnf install -y PKG` to try something is fine; remove it or add it after.
- Remove: ask alex first (dependents may go too: read what `sudo dnf remove PKG` lists before saying yes; run
  it with `--assumeno` to see). Remove its line from `packages.txt` too.
- History: `dnf history list`, `dnf history info ID`; `sudo dnf history undo ID` to roll one back (ask first).
- Not in Fedora: llama.cpp and barec are built from source, Chawan installed from its static build, all at
  pinned versions (`bin/llama-setup`, `BAREC_REV` and `CHAWAN_VER` in `install.sh`). Follow that pattern only when no package will do; no COPR or third-party repo
  without alex's yes.
- `-y` always: there is no one to answer dnf's prompt in a headless command.
