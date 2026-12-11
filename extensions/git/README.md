# git

## What

A tool for the git and ssh half of the loop balaur-os develops itself by, on whatever git
host carries the repository — the pull request is the person's, opened and merged by hand
on the host's page. `key` makes the key (`~/.ssh/id_ed25519`, ed25519, no passphrase:
pushes run unasked) and prints it with the steps to add it (a deploy key of this
repository, with write access); once the host greets the key — ssh is asked in batch
mode, a denial means not added and any answer means let in — it switches the origin
remote from its https form to the scp shape `git@host:path.git`, so every push and fetch
goes through the key (a remote that already is ssh, or carries an ssh port, is left
alone). `propose` pushes the current branch (which must have a commit past the base,
`main` unless the input says another) and prints the branch names, the repository's page
derived from the origin url, and the title and body, for the person to open the pull
request by hand; it refuses a base branch, a repo with no commit and a push without the
key with a message that says what to do. `sync` fetches origin, prunes what is gone from
there, fast-forwards the local `main` (making it, if absent) and lists the commits that
arrived.

No token, no app, no provider in the code: the origin url is parsed generically (host,
ssh port, user, path, web page), and the tool cannot open, read or merge a pull request.
Nothing is written to git's global configuration. What the person merges is what the
installer clones. Branch protection on `main` (require a pull request) is the person's
to turn on: the key could push `main` directly, protection is what makes the loop hold.

## Test

    ~/balaur-os/extensions/git/check

The check runs offline: it makes keys, temp repos and a temp bare origin, and does not
call any host. The parts that need the person's key added on the host — the greeting, the
switch of origin, a real push — were tried by hand; SOURCES.md says what and where.

## Needs

git, openssh (`ssh`, `ssh-keygen`), `jq`, and `mktemp` from BusyBox. Nothing to install.

## Remove

Delete the folder (as root, from `/usr/local/share/balaur/extensions`, through
`doas balaur-ship` after removing it from the repository). Undo the rest by hand, if
wanted: delete the deploy key on the host, delete the key pair (`~/.ssh/id_ed25519` and
`.pub`), and point origin back with
`git remote set-url origin https://host/owner/repo`.
