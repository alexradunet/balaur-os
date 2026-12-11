# read

## What

A tool that prints a text file, or a range of its lines. balaur keeps only the last 30,000
characters of a tool's result, so `cat` on a long file through `sh` gives the model the end
of the file and drops its start. `read` returns up to 28,000 characters of whole lines, as
they are in the file (no line numbers, so the text can go straight into `edit`), and when
more lines follow it ends with a note such as `[Lines 1-612 of 2000. Use offset=613 to
continue.]`. A line longer than a whole result is cut, with the `sed` and `cut` command
that shows its rest. A folder, a missing file and a file with NUL bytes are refused with what
to use instead.

The inputs (`path`, `offset`, `limit`) are the ones the pi coding agent's `read` takes
(SOURCES.md), which models have met before.

## Test

    ~/balaur-os/extensions/read/check

## Needs

`jq`, and `awk`, `head`, `tr` and `wc` from BusyBox. Nothing outside this folder.

## Remove

Nothing to undo: delete the folder (as root, from `/usr/local/share/balaur/extensions`,
through `doas balaur-ship` after removing it from the repository). The `edit` and `write`
tools name `read` in their descriptions and error messages: change those lines too.
