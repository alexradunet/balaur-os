# github

## What

A tool for the git and ssh half of the loop balaur-os develops itself by — the pull
request is the person's, opened and merged on GitHub by hand. `key` makes the deploy key
(`~/.ssh/id_ed25519`, ed25519, no passphrase: pushes run unasked) and prints it with the
steps to add it on GitHub (a deploy key of this repository, with write access); once
GitHub greets the key, it switches the origin remote to `git@github.com:owner/repo`, so
every push and fetch goes through the key. `propose` pushes the current branch (which
must have a commit past the base, `main` unless the input says another) and prints the
compare link with the title prefilled, and the title and body as text, for the person to
open the pull request; it refuses a base branch, a repo with no commit and a push without
the key with a message that says what to do. `sync` fetches origin, prunes what is gone
from there, fast-forwards the local `main` (making it, if absent) and lists the commits
that arrived.

No token, no GitHub app, no credential helper: the tool cannot open, read or merge a pull
request, and nothing is written to git's global configuration. What the person merges is
what the installer clones. Branch protection on `main` (require a pull request) is the
person's to turn on: the key could push `main` directly, protection is what makes the
loop hold.

## Test

    ~/balaur-os/extensions/github/check

The check runs offline: it makes keys, temp repos and a temp bare origin, and does not
call GitHub. The parts that need the person's key added on GitHub — the greeting, the
switch of origin, a real push, the link's prefill — were tried by hand; SOURCES.md says
what and where.

## Needs

git, openssh (`ssh`, `ssh-keygen`), `jq`, and `mktemp` from BusyBox. Nothing to install.

## Remove

Delete the folder (as root, from `/usr/local/share/balaur/extensions`, through
`doas balaur-ship` after removing it from the repository). Undo the rest by hand, if
wanted: delete the deploy key on GitHub (Settings → Deploy keys), delete the key pair
(`~/.ssh/id_ed25519` and `.pub`), and point origin back with
`git remote set-url origin https://github.com/owner/repo`.
