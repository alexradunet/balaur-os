# github

This repository develops itself through pull requests, the `github` tool makes them. Keep
`main` even with GitHub (`sync`), do a change on a branch named `balaur/<topic>`, commit it,
then `create` with a `title` and a `body` describing what and why: the branch is pushed and
the pull request opened; `draft: true` opens it as a draft. The person reviews and merges it
on GitHub; `list` and `show` read the state meanwhile, and after a merge `sync` brings
`main` back and lists what arrived. A change to extensions or skills is installed with
`doas balaur-ship` after that. The token in ~/.balaur/github.token is the person's: never
print it, never write it anywhere else, and when it expires ask for a new one.
