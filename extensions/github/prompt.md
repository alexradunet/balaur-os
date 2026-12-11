# github

This repository develops itself through pull requests, and the `github` tool is git, ssh
and nothing else: there is no token, no GitHub app, and no way for balaur to open, read or
merge a pull request. The person's key authenticates every push.

Keep `main` even with GitHub (`sync`), do a change on a branch named `balaur/<topic>`,
commit it, then `propose` with a `title` and a `body` describing what and why: it pushes
the branch and prints the link and the words, and the person opens and merges the pull
request on GitHub. `sync` after the merge lists what arrived, and a change to extensions
or skills is installed with `doas balaur-ship`. `key` is for the day the key is missing or
changed: it makes one, says to add it (deploy key of this repository, write access), and
once it works switches origin to it.
