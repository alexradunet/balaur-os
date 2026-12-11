description: How a change to a git repository (this system's own, ~/balaur-os, above all) leaves the machine: as a pull request the person opens, or as a push straight to main, as they choose each time; the ssh key that pushes; bringing main even afterwards. Load it before the first push.

# Sending a change out with git

A change to `~/balaur-os`, the repository this system is built from, leaves the machine
with plain `git` over ssh, on whatever git host carries the repository. There is no token
and no app: you cannot open, read or merge a pull request. The person does that by hand,
on the host's page.

Three rules come before any command:

- **The person chooses the way, for each change.** Ask them, in words, whether this change
  goes as a pull request or straight to `main`, and wait for the answer. Never choose for
  them, and ask again for the next change.
- **Never force a push**: no `--force`, no `-f`, no `+branch`. A push the host refuses is
  an answer, not an obstacle.
- **Write `git push` plainly**, after a `cd` into the repository. The permission gate asks
  the person once more about a push that names `main`. It reads the text of the command,
  so it is a second look and not a boundary. What decides whether `main` takes a push
  without a pull request is a rule on the host, which is the person's to set.

## The change, on a branch

    cd ~/balaur-os && git checkout -b balaur/<topic>

Change, run `./check`, then commit one logical change with a message as AGENTS.md's
"Commits" section says. If git answers `Author identity unknown`, ask the person for a
name and email (the `extensions` skill shows how to set them).

## As a pull request

    cd ~/balaur-os && GIT_TERMINAL_PROMPT=0 git push -u origin balaur/<topic>

`GIT_TERMINAL_PROMPT=0` keeps git from asking for a name or a password on the person's
terminal: a push that would need one fails, and says so. Then:

- Lines that start with `remote:` are the host's own answer. Many hosts print the link
  that opens the pull request there: pass it on.
- Give the person the title and the body for the pull request (what changed, and why).
  They open it and merge it on the host's page.
- Never push `main` this way: a pull request comes from a branch of its own.

## Straight to main

Only when the person chose this way for this change:

    cd ~/balaur-os && GIT_TERMINAL_PROMPT=0 git push origin balaur/<topic>:main

- `! [rejected] ... (fetch first)`: origin's `main` has commits yours lacks. Put the
  change on top and try again: `git fetch origin && git rebase origin/main`, run the
  checks again, push again. Never force it.
- A refusal in the host's words (`remote: ...`): the host wants a pull request for `main`.
  Tell the person, and send the branch as a pull request instead.

## Afterwards: bring main even

After the person merged the pull request, or after the push to `main`:

    cd ~/balaur-os && git fetch --prune origin
    git checkout main && git merge --ff-only origin/main

From another branch, without leaving it: `git fetch . origin/main:main`. Then
`git log --oneline <old>..main` lists what arrived. A change to the extensions or the
skills is installed with `doas balaur-ship`, and one to the core with `balaur --rebuild`
(the `upgrades` skill).

## What a failed push means

| git says | What to do |
| --- | --- |
| `terminal prompts disabled` | origin is an https url and the host asked for a name: set up the key, below |
| `Permission denied (publickey)` | The host does not know the key, or the key may not write to this repository: the key, below |
| `Host key verification failed` | This machine has never met the host over ssh: step 4 below |
| `cannot run ssh` | There is no ssh client: step 1 below |

## The key that pushes

Once for each machine and repository. `~/.ssh/id_ed25519` is the key; never print the
private half, and never make a second key over an existing one.

1. `command -v ssh ssh-keygen`. An install without SSH has neither: ask the person, then
   `doas apk add openssh-client-default` *(not tried on an install without SSH)*.
2. If `~/.ssh/id_ed25519` is not there, make the pair, with no passphrase so that a push
   runs unasked:

       mkdir -p ~/.ssh && chmod 700 ~/.ssh
       ssh-keygen -q -t ed25519 -C "balaur push key" -f ~/.ssh/id_ed25519 -N ""

3. Show the person the public half (`cat ~/.ssh/id_ed25519.pub`). They add it on the host
   as a deploy key of this repository only, with write access. Not as a key of their
   account: that one could write to every repository they have.
4. The host's own key. `ssh-keygen -F <host>` prints nothing when this machine has never
   met the host. Only the person can vouch for a host, so they type at your prompt:

       $ ssh -T git@<host>

   ssh shows the host's fingerprint and asks. They compare it with the one the host
   publishes, and answer yes only when it is the same.
5. Test the key, offering only this one:

       ssh -o BatchMode=yes -o ConnectTimeout=15 -o IdentitiesOnly=yes -i ~/.ssh/id_ed25519 -T git@<host>

   Exit code 255 is ssh's own failure (no connection, an unknown host, `Permission
   denied`: the key is not added yet). Any other code is the host's greeting after it let
   the key in; hosts greet and close. If it says `REMOTE HOST IDENTIFICATION HAS CHANGED`,
   stop and tell the person: the host changed its key, or something sits in between.
6. Point origin at ssh, if it is an https url (`git remote get-url origin`):

       git remote set-url origin git@<host>:<owner>/<repository>.git

   Whether the key may write to this repository shows at the first push.

## Tried

Development VM, Dec 11, 2026, against a bare repository standing in for the host: the
push of a branch with `-u`, the push of a branch to `main`, the refusal when origin's
`main` had moved and the push after `git rebase origin/main`, `git fetch --prune`,
`git merge --ff-only` and `git fetch . origin/main:main`, `git remote set-url`, and
`ssh-keygen -F` for a host never met. On an installed system with GitHub as the host
(SOURCES.md): the key pair, the deploy key, the greeting of `ssh -T`, and a push through
the key.
