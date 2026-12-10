# manuals

## What

Prompt text, no tool: it tells the model to read a command's manual page before it uses a
flag it is not sure of, and how to read one through `sh`. In the first session on a clean
install the model guessed `rc-status --running`, which does not exist (SOURCES.md, Dec 10,
2026). The pages come from Alpine's `docs` package, which the installer adds: it pulls in
`mandoc` (the `man` command), `man-pages`, and the `-doc` package of every installed package.
The installer also adds `mandoc-apropos`, the index behind `man -k`: its apk trigger runs
`makewhatis` after every change in `/usr/share/man`.

`man` writes bold as overstrike (`N`, backspace, `N`) when its output is not a terminal, and
mandoc has no option to turn that off. `-T markdown` avoids it for mdoc pages only (OpenRC,
tmux) and fails on man(7) pages (git). So the prompt shows `sed 's/.\x08//g'`, which works on
both and in BusyBox `sed`.

## Test

On the device:

    man rc-status | sed 's/.\x08//g' | grep -c "$(printf '\b')"    # prints 0
    man git-log | sed 's/.\x08//g' | head -4                         # plain text
    man -k runlevel                                                  # finds rc-status

## Needs

The `docs` and `mandoc-apropos` packages. Without `docs`, `man` is missing, and the prompt
tells the model to ask.

## Remove

Nothing to undo: delete the folder (as root, from `/usr/local/share/balaur/extensions`,
through `doas balaur-ship` after removing it from the repository). The manual pages stay
until `doas apk del docs mandoc-apropos`.
