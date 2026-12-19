---
name: updates
description: Update the system - check what is waiting, read security advisories, upgrade, decide on a reboot,
  bump pinned builds (llama.cpp, barec). Use when alex asks to update or the status shows updates waiting.
---
# Updates

## Fedora packages

1. What is waiting: `dnf check-upgrade` (refreshes metadata), `dnf advisory list --security --updates`,
   `dnf advisory info ID` for what an advisory fixes.
2. Upgrade: security advisories go in without asking (alex, 2026-12-19): `sudo dnf upgrade --refresh --security`.
   Everything else waits for his yes. Read the output for failed scriptlets and `.rpmnew` files
   (`sudo find /etc -name '*.rpmnew'`): a `.rpmnew` next to a file balaur copies means the vendor default
   changed; compare and say what to do.
3. After: `dnf needs-restarting` (reboot needed?), `dnf needs-restarting -s` (services to restart).
   Restart services yourself, except `llama-server` and anything that ends alex's session (kmscon): ask.
   A new kernel or firmware needs a reboot: tell alex, never reboot yourself.
4. Something broke: `dnf history list`, `dnf history info last`; `sudo dnf history undo last` with alex's yes.
   An older kernel is in the boot menu.

Fedora release upgrades (`dnf system-upgrade`) only when alex asks, after reading the release's common bugs.

## Pinned builds

- llama.cpp: `TAG=` in `bin/llama-setup`. To bump: check the release notes for the model's arch, change TAG,
  commit, and tell alex to run `llama-setup && systemctl --user restart llama-server` (it restarts your model).
- barec: `BAREC_REV=` in `install.sh`, a commit of github.com/alexradunet/barec; read its CHANGELOG.md
  between the revs. `./install.sh` rebuilds it; the running barec keeps the old binary until it restarts.
