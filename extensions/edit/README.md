# edit

## What

A tool that changes a file by replacing one exact piece of its text. With only `sh`, the
model changed files by writing diffs for `patch` by hand or by rebuilding a file from `sed`
line ranges, and both often went wrong (see SOURCES.md, Dec 10, 2026). `edit` matches the
text with jq, so no quoting or diff format is involved, and it changes nothing unless the
text is in the file exactly once. New files are still written with `sh`.

The permission gate asks before an `edit` of balaur's core or a shipped extension, as it does
for `sh`.

## Test

    ~/balaur-os/extensions/edit/check

## Needs

`jq`, and `mktemp`, `od` and `stat` from BusyBox. Nothing outside this folder.

## Remove

Nothing to undo: delete the folder (as root, from `/usr/local/share/balaur/extensions`,
through `doas balaur-ship` after removing it from the repository).
