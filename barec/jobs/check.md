Daily check of balaur. Run `balaur-status`, apply the security updates (`sudo dnf upgrade --refresh
--security` — they go in without asking, alex 2026-12-19), then look into what it flags: failed units, errors this boot that
are new or repeat, a disk past 85%, memory pressure, the model down, security advisories, a kernel waiting for
a reboot, drift between the repo and the system, unpushed commits, and inbox reports older than a week. Use
the diagnose and updates skills where they help.

Change nothing else: no installs, no other upgrades, no restarts, no edits, no commits, no sudo that writes.
After upgrading, run `dnf needs-restarting`: if a reboot waits because of it, say so in the report.

If something needs alex, write one report to `~/.local/state/balaur/inbox/$(date +%Y%m%d-%H%M)-check.md`
(write it as a `.tmp` file, then `mv` it to its name). Start it with one line saying what needs attention,
then for each item: what you found, why it matters, and the fix you propose (commands, or a change to the
repo). Plain package updates without security fixes are not worth a report. Security updates that went in are
worth one line even when nothing else needs attention: what went in, and whether a reboot waits. Known noise, not worth one: the
kernel lines "RDSEED32 is broken" and "TDX not supported".

If nothing needs alex, write no report. Your final reply is one line: what you checked, and the report's
path or "no report".
