# github

## What

A tool that pushes branches and opens pull requests on GitHub, the loop balaur-os develops
itself by: the model commits a change on a branch, `create` pushes the branch and opens the
pull request (from the current branch, into `base`, which is `main` unless the input says
another), the person reviews and merges it on GitHub, and `sync` fast-forwards the local
`main` to what is on GitHub and lists the commits that arrived, pruning the branches that
are gone from there. In between, `list` prints the open pull requests and `show` prints
one: its state, who merged it, the diff size and its address. An open pull request for the
same branch is reported instead of a failure, and a draft can be opened with `draft: true`
and marked ready for review on GitHub.

Everything runs on git, BusyBox wget and jq over the REST API, all already installed. The repo
is the `origin` remote, or the input's `repo`; the git repository to work in is the input's
`path`, else the working folder. The GitHub token is a fine-grained one
the person created (contents and pull requests, this repo only) kept at
`~/.balaur/github.token`: it is read for every call, printed to no one, and no git
configuration is written; pushes authenticate through the `askpass` in this folder, which
hands git the token and nothing else. A wrong or expired token is a clear error for the
person, not a guess: GitHub's status is turned into the message.

Until this extension is shipped, the permission gate asks the person about every call of
the tool; shipped, its calls are allowed like the other shipped tools'.

## Test

    ~/.balaur-os/extensions/github/check

## Needs

git, `jq`, and `wget` from BusyBox (nothing to install); the network and
`~/.balaur/github.token` for the parts of the check that call GitHub (only reads: `list`,
and one pull request that is not there). Without a token the check still runs the offline
cases and says the calls were not checked.

## Remove

Delete the folder (as root, from `/usr/local/share/balaur/extensions`, through
`doas balaur-ship` after removing it from the repository). Nothing was written anywhere
else: not to git's configuration, not to a remote. `~/.balaur/github.token` is the person's
to keep or delete.
