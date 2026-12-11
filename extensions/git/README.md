# git

## What

A tool for how a change to a git repository leaves this machine, with git and ssh only, on
whatever git host carries the repository. The person chooses the way for each change, and
balaur asks which (`prompt.md`):

- `propose` pushes the current branch and prints what the host answered (a host may print
  the link that opens a pull request there), the repository's page, and the title and body. The
  person opens and merges the pull request by hand. It never pushes `main`, the base or
  origin's default branch, whatever the input says.
- `direct` pushes the current branch's commits straight to `main` (or the `base` given),
  with no pull request. The extension's hook (`hooks.json`, `ask`) asks the person about
  this call every time, with yolo off. A push is never forced: when origin's `main` has
  moved, it says to sync first. A host that refuses the push is quoted.
- `sync` fetches origin, prunes the remote branches that are gone from there,
  fast-forwards the local `main` (making it, if absent) and lists the commits that arrived.
- `key` makes the key (`~/.ssh/id_ed25519`, ed25519, no passphrase: pushes run unasked) and
  prints it with the steps to add it, as a deploy key of this repository only, with write
  access. Called again, it offers the host this key and no other. Only an answer from the
  host itself counts as let in: when ssh fails by itself (no connection, a refused key, an
  unknown or changed host key) nothing is changed and the message says what to do. Once
  let in, an https origin is switched to `git@host:path.git`; an ssh origin is left alone.

The host's own key is the person's to vouch for. The tool never accepts one: it prints the
`$ ssh -T ...` line for the person to type, and they compare the fingerprint ssh shows with
the one the host publishes.

No token, no app, no provider in the code. The origin url is read generically: https with
or without a web port, `ssh://` with or without a user and a port, and the scp shape with
any user. The page is exact for an https origin and a guess from the names for an ssh one,
and it is said which. Nothing is written to git's global configuration.

None of this is a boundary. `sh` can run `git push` with the same key, and the hook only
asks about this tool's `direct`. What decides whether `main` takes a push without a pull
request is a rule on the host, which is the person's to set.

## Test

    ~/balaur-os/extensions/git/check

The check runs offline: temp repos, bare origins standing in for a host, a temp home for
the keys, and a stand-in for `ssh` that answers what each case tells it to. What needs a
real host (the greeting, a real push, a host that refuses a direct push) is in SOURCES.md,
with what was tried and what was not.

## Needs

`git`, `jq` and BusyBox, which every install has, and openssh's client (`ssh`,
`ssh-keygen`), which an install without SSH does not have: the installer adds openssh only
when it is given an SSH key. `key` says so when they are missing; the person's yes, then
`doas apk add openssh-client-default`. `sync` over an https origin works without them.

## Remove

Delete the folder (as root, from `/usr/local/share/balaur/extensions`, through
`doas balaur-ship` after removing it from the repository). The hook goes with the folder.
Undo the rest by hand, if wanted: delete the deploy key on the host, delete the key pair
(`~/.ssh/id_ed25519` and `.pub`) and the host's line in `~/.ssh/known_hosts`, point origin
back with `git remote set-url origin https://host/owner/repo`, and
`doas apk del openssh-client-default` if it was added for this.
