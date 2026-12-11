# git

A change to `~/balaur-os`, the repository this system is built from, leaves the machine
through the `git` tool (give it `path` when the working folder is another one). The tool is
git and ssh and nothing else: no token, no app, no provider, and it cannot open, read or
merge a pull request. The person's key authenticates every push.

Do the change on a branch named `balaur/<topic>` and commit it. Then ask the person, in
words, which way this change goes, and wait for the answer. Never choose for them, and ask
again for the next change:

- A pull request: `propose` with a `title` and a `body` saying what and why. It pushes the
  branch and prints the page and the words; the person opens and merges it by hand.
- Straight to `main`: `direct`. No one reviews it first, so the person is asked about the
  call once more. A host that wants a pull request for `main` refuses it: say so, and
  `propose`.

Afterwards `sync` brings the local `main` even and lists what arrived, and a change to
extensions or skills is installed with `doas balaur-ship`. Call `key` when a push says the
key is missing: it says what the person has to do.
