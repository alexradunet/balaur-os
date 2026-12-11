# git

This repository develops itself through pull requests on whatever git host carries it, and
the `git` tool is git, ssh and nothing else: there is no token, no app, no provider in the
code, and no way for balaur to open, read or merge a pull request. The person's key
authenticates every push.

Keep `main` even with the host (`sync`), do a change on a branch named `balaur/<topic>`,
commit it, then `propose` with a `title` and a `body` describing what and why: it pushes
the branch and prints the branch names, the repository's page and the words, and the person
opens and merges the pull request there by hand. `sync` after the merge lists what
arrived, and a change to extensions or skills is installed with `doas balaur-ship`. `key`
is for the day the key is missing or changed: it makes one, says to add it as a deploy key
with write access, and once the host greets it switches origin to the ssh form.
