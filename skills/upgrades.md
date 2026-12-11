description: How to change the system safely: upgrading Alpine's packages, the kernel and boot loader, editing a file in /etc, updating balaur itself and the shipped extensions. Load it before apk upgrade, an edit in /etc, git pull in ~/balaur-os, or a rebuild.

# Upgrading the system

An upgrade is the most frequent risky change on this machine. Alpine does not keep the
old version of anything: the new kernel replaces the old one, and apk has no "undo".
So look first, change one thing at a time, and know the way back before you start.

## Alpine's packages

1. Look before you change: `apk update && apk upgrade --simulate`. Read the list.
2. **Stop and ask the person** when the list contains any of these, and say which:
   the kernel (`linux-lts`, `linux-firmware*`), the boot loader (`grub*`), `musl`,
   `busybox`, `openrc`, `apk-tools`, `openssh*`, `doas`. A mistake in one of them can
   leave a machine that does not boot or that nobody can log in to.
3. Upgrade: `doas apk upgrade`. The person types their password: that is their yes.
4. After the upgrade:
   - **GRUB was upgraded:** run `doas grub-install` (on this UEFI system:
     `doas grub-install --target=x86_64-efi --efi-directory=/boot/efi`). Alpine's
     release notes required it for both 3.24 and 3.25. Without it the machine can stop
     at the boot loader on the next start.
   - **A running service was upgraded** (`openssh`, `chrony`, anything in `rc-status`):
     restart it, `doas rc-service <name> restart`. The upgrade replaces the files, not
     the program already running from the old ones.
   - **The kernel was upgraded:** it takes effect at the next boot. Ask the person
     before rebooting, and tell them the rescue path first (below).
5. Check: `rc-status` shows no crashed service, `apk audit --system` shows no
   surprise, and the thing the person cares about still works.

Never mix repositories of two Alpine releases, or of a release and `edge`, in
`/etc/apk/repositories`. Moving to a new Alpine release is its own task: change every
line of that file to the new version, then `doas apk upgrade --available`, and read
that release's notes first (alpinelinux.org/releases).

## The way back

- **One package:** apk keeps every file it downloads in `/var/cache/apk` (the installer
  links `/etc/apk/cache` there). The version from before an upgrade is still in that
  folder: `ls /var/cache/apk/<name>-*`, then `doas apk add /var/cache/apk/<file>.apk`.
  That files stay in the cache was tried (Dec 9, 2026); installing an older one from it
  was not yet, so try it in the development VM before relying on it.
  The cache grows; `doas apk cache clean` removes files no installed package uses, so
  run it only once the upgrade has proved itself.
- **The kernel:** there is no pin in `/etc/apk/world`. An exact version pin would
  break a reinstall as soon as Alpine's mirrors drop that build, and a pinned kernel
  misses security fixes. The gate is step 2 above: a kernel change always goes to the
  person. If a new kernel fails, the old package in `/var/cache/apk` is the way back.
- **A machine that does not boot or log in:** boot the Alpine USB stick, mount the
  disk and repair it from there; or reinstall with the one-line installer (the home
  folder is worth a backup before any kernel or boot loader change). The getties are
  never touched. The user `balaur` gets a plain shell on tty2 (on tty1 and the serial
  console its login starts balaur), and root gets one on every console.
- **In the development VM** the person can take a snapshot first (`vm/vm.sh snap` on
  the host). Ask for one before a kernel or boot loader change there.

## A file in `/etc`

`/etc` is a git repository, kept by etckeeper. Only root can read it (it holds
`/etc/shadow`), and it has no remote: never add one, and never copy it elsewhere.

1. See what the file looked like before: `doas git -C /etc log --oneline -- <file>`.
2. Change it (with `doas`), then check that the service it belongs to still works.
3. Record it with the reason: `doas etckeeper commit "why this changed"`.
4. To undo: `doas git -C /etc revert <commit>`, then restart the service. The
   repository is `/etc` itself, so the revert changes the running system's file.

etckeeper also commits by itself before and after every apk run, so a package's own
changes to `/etc` are in the history too. Keep Balaur's own settings in files named
`balaur*` in drop-in folders (`/etc/profile.d`, `/etc/ssh/sshd_config.d`), not as edits
to a file a package owns.

## balaur itself

balaur runs from a copy of its build in `~/.balaur/bin/`. A new build never
overwrites the running one.

1. `cd ~/balaur-os && git fetch && git log --stat HEAD..origin/main`: read what would
   change before taking it. Changing your own core needs the person's yes.
2. `git pull`, then `./check`: every test of the repository, the core's among them.
3. `balaur --rebuild` (in a shell, not through yourself: the person runs it, or you
   run it and they restart balaur). It builds, checks that the new binary starts, keeps
   the old one as `balaur.prev` and switches.
4. If the new one misbehaves: `balaur --previous` runs the build from before.

## The shipped extensions and skills

They are root's copy in `/usr/local/share/balaur/`, made from the repository at install
time. A `git pull` changes the repository, not the copy: the permission gate you run
under stays the reviewed one until the person installs the new one with
`doas balaur-ship`. Before they do, show them what changed:
`diff -r ~/balaur-os/extensions /usr/local/share/balaur/extensions`, and run
`~/balaur-os/extensions/permission-gate/check` if the gate is among the changes.

`balaur-ship` installs extensions and skills only. The `balaur` command and `balaur-ship`
itself are root's files too (`/usr/local/bin`), put there by the installer. When one of
them differs from `install/` in the repository, `balaur` says so as it starts. The person
reads what changed and installs it *(not tried)*:

    doas install -m 755 ~/balaur-os/install/balaur /usr/local/bin/balaur

`~/balaur-os/install/verify` compares the installed system with what PLAN.md says keeps it
safe (root's files, the doas rules, SSH, `/etc` under git). Run it after any of the steps
above; with `doas` it also reads what only root can.

A change of your own to `~/balaur-os` goes the other way, with plain git: load the `git`
skill. Ask the person whether it goes as a pull request or straight to `main`.
