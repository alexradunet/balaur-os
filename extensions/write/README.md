# write

## What

A tool that writes a whole file: a new one, or all of an existing one. With only `sh`, a new
file is a here-document, where the shell's quoting or a line equal to the delimiter can change
what lands in the file. `write` takes the text as one JSON string and prints it with jq,
exactly. It makes the folders missing from the path. An existing file is replaced without a
question, in place, so it keeps its mode, owner and links; the result says how many lines the
old file had. To change part of a file there is `edit`.

The inputs (`path`, `content`) are the ones the pi coding agent's `write` takes (SOURCES.md).

The permission gate asks before a `write` to balaur's core or a shipped extension, as it does
for `edit` and `sh`.

## Test

    ~/balaur-os/extensions/write/check

## Needs

`jq`, and `mktemp`, `stat` and `wc` from BusyBox. Nothing outside this folder.

## Remove

Nothing to undo: delete the folder (as root, from `/usr/local/share/balaur/extensions`,
through `doas balaur-ship` after removing it from the repository). The `edit` tool names
`write` in its description and in one error message: change those lines too.
