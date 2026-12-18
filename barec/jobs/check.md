Daily check of balaur. Run `balaur-status`, then look into what it flags: failed units, errors this boot that
are new or repeat, a disk past 85%, memory pressure, the model down, security advisories, a kernel waiting for
a reboot, drift between the repo and the system, unpushed commits, and inbox reports older than a week. Use
the diagnose and updates skills where they help.

Change nothing: no installs, upgrades, restarts, edits, commits, or sudo that writes.

If something needs alex, write one report to `~/.local/state/balaur/inbox/$(date +%Y%m%d-%H%M)-check.md`
(write it as a `.tmp` file, then `mv` it to its name). Start it with one line saying what needs attention,
then for each item: what you found, why it matters, and the fix you propose (commands, or a change to the
repo). Plain package updates without security fixes are not worth a report. Known noise, not worth one: the
kernel lines "RDSEED32 is broken" and "TDX not supported".

If nothing needs alex, write no report. Your final reply is one line: what you checked, and the report's
path or "no report".
