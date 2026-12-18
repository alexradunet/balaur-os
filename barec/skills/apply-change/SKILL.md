---
name: apply-change
description: Make a lasting change to the system (a config, a package, a service, a script) through the balaur
  repo, install.sh and a commit. Use for any change meant to survive a rebuild.
---
# A lasting change

The system is whatever `~/Projects/balaur` installs. Change the repo, apply it, check it, commit it.

1. `balaur-status`: know the state first. Fix drift you did not cause only if alex asks.
2. Read the repo's `AGENTS.md`, the `README.md` section for the part you touch, and `git log -- PATH` for
   its history. Check what a tool supports in its man page, `--help` or terminfo before relying on it.
3. Edit the repo. Where things go:

   | What | In the repo | How install.sh applies it |
   |---|---|---|
   | a package | `packages.txt`, under a comment saying why | `dnf install` of the missing ones |
   | a user config or script | its folder (`tmux/`, `bin/`, `bash/`, `systemd/`, `barec/`) | `link SRC DST` line: symlink |
   | a system config | `etc/PATH`, mirroring `/etc/PATH` | `sysfile etc/PATH`: copied with sudo, old one backed up |
   | a user unit | `systemd/` | linked, then `systemctl --user daemon-reload` |
   | a build from source | `bin/llama-setup`, or a pinned rev in `install.sh` | rebuilt when the pin changes |

   A new file needs its `link` or `sysfile` line, and a row in the README's Layout table. Keep comments short
   and about why. `install.sh` must stay idempotent: guard every step so a re-run does nothing new.
4. `cd ~/Projects/balaur && ./install.sh`, then reload or restart what changed (it says when). Never restart
   `llama-server` yourself.
5. Check it works (run it, `systemctl status`, `balaur-status`: no new drift, no failed units).
6. `git add` the files you changed (not `reports/` or `research_notes/`, those are alex's), commit with a
   message `area: what and why`, and `git push origin main`.

A quick experiment can be done by hand first; once it works, make it a lasting change or undo it.
