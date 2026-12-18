---
name: services
description: systemd on balaur - system vs user units, the units in the repo, timers, barec jobs and failure
  triage. Use to add, change, schedule or inspect a service or timer.
---
# Services (systemd)

## Two managers

- **System** (`sudo systemctl ...`): kmscon on the VTs (`kmsconvt@tty1..`), sshd, NetworkManager, firewalld,
  dnf-makecache.timer. Configs from the repo's `etc/` (copied by `install.sh`).
- **User** (`systemctl --user ...`, no sudo): `llama-server.service` (your model: never restart it),
  `barec@.service`, `barec-check.timer`, `barec-triage@.service`. Files in the repo's `systemd/`, linked into
  `~/.config/systemd/user/`. alex has no linger: user units run while alex is logged in (tty1 is).

## Inspect

`systemctl [--user] status UNIT`, `systemctl [--user] cat UNIT` (the file and its drop-ins),
`systemctl [--user] list-timers`, `systemctl [--user] --failed`, `journalctl [--user] -u UNIT -b`,
`systemd-analyze [--user] verify FILE` before installing a new unit, `systemd-analyze blame` for boot time.

## Change

A new or changed unit goes into the repo (apply-change skill): a user unit in `systemd/` with a `link` line,
a system unit or drop-in in `etc/systemd/system/` with a `sysfile` line; then `daemon-reload`. Override a
vendor unit with a drop-in (`UNIT.d/NN-name.conf`), never by editing `/usr/lib/systemd`.

## barec jobs

- `barec@NAME.service` runs the task in `~/.config/barec/jobs/NAME.md` headless in `~`; output in
  `journalctl --user -u barec@NAME`. Job files live in the repo's `barec/jobs/` (linked).
- Schedule one with a timer (`systemd/barec-check.timer` is the model: `Unit=barec@check.service`,
  `OnCalendar=`, `Persistent=true`), enabled in `install.sh`.
- A job that must reach alex writes a report to `~/.local/state/balaur/inbox/`.

## Failure triage

Every service, system and user, has `OnFailure=barec-triage@%n.service` (top-level drop-ins
`etc/systemd/system/service.d/` and `systemd/service.d/`). It runs `barec-triage`, a headless barec that
looks and writes an inbox report, at most one per unit per 6 hours. barec's own units are masked out of it
(by `install.sh`), so a triage never triages itself.
