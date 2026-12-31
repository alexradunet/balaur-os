# Balaur OS

One body, a head for each machine. The balaur is the many-headed dragon of Romanian folk tales. Here its body is this
repository, one [Nix](https://nixos.org) flake that describes Alex's machines whole, and its heads are the machines:

- `laptop`, with niri;
- `server`, a VPS reached over SSH;
- `tablet`, Android with Nix-on-Droid: no NixOS, but built from the same files ([The tablet](#the-tablet)).

What the heads share is written once. A new machine is a new file in `modules/hosts/`, and the dragon on the desktop, which
counts them, grows a head. Heads come up from the ground beside the others: none depends on another to run.

**[The website](https://alexradunet.github.io/balaur-os/)** tells it with pictures.

```
flake.nix            the inputs; imports everything in modules/
modules/
  configurations.nix what a machine is made of: nixos.base, .pc, .server, and home.* for the user's files
  hosts/             what only one machine has: disk, boot, hardware; and the whole tablet
  ssh.nix            who gets in where
  balaur-pull.nix    how a push reaches the machines
  install/           the two installers
  ...                a file or folder per feature
site/                the website
```

It follows the [dendritic pattern](https://github.com/mightyiam/dendritic): every `.nix` file is a module of one
configuration, holds one feature for all machines, and is imported by being there. To add a feature, add a file.

## Use

```sh
balaur-status                             # how is this machine?
sudo nixos-rebuild test --flake .         # try what is here, until the next boot
sudo nixos-rebuild switch --flake .       # keep it
sudo nixos-rebuild switch --rollback      # go back; older ones are in the boot menu
nix build -L .#machines-test              # both machines in VMs: logins, vault, niri, tools
nix shell nixpkgs#NAME                    # a program, for now only
```

`git add` new files first: Nix does not see untracked ones.

**Updates come by themselves.** Every 15 minutes `balaur-pull` takes the newest `main` from GitHub and switches to it
(`sudo balaur-pull` does it now). Every night GitHub updates `flake.lock`, builds both machines and the tablet's
programs, and commits it if they
build: newer packages, security fixes included. Nothing reboots by itself; `balaur-status` says when a new kernel waits.

`balaur-pull` waits, and says why in the `inbox`, while a machine runs something that is not on `main`, and when logins,
sudo, the firewall or the network would change. For those, look, and `nixos-rebuild switch` yourself.

Whoever can push to `main` is root on both machines: the GitHub account, the server's deploy key, and the nightly update.

## Install the laptop

This erases it. Do it before the server, and keep the Debian server running meanwhile.

1. **Copy the home directory to a USB disk**, without fail: the SSH key in it is the way in to the server. Close
   LibreWolf first.
   ```sh
   tar -C ~ --exclude=./.cache -czf /media/usb/home.tar.gz . && tar -tzf /media/usb/home.tar.gz | grep id_ed25519
   ```
2. Start the laptop from a USB stick with the [minimal NixOS ISO](https://nixos.org/download/#nixos-iso). Do not run
   its own installer. Secure Boot must be off.
3. Join the Wi-Fi with `nmtui`, and mount the disk with the copy: `lsblk`, then `sudo mount /dev/sdX1 /mnt2` (after
   `sudo mkdir /mnt2`).
4. ```sh
   sudo nix --extra-experimental-features 'nix-command flakes' run \
     github:alexradunet/balaur-os#install-laptop -- /mnt2/home.tar.gz
   ```
   It shows the disk and asks before it erases, then asks for the disk's passphrase and, at the end, your password.
5. `reboot`. Log in on the first console: it becomes niri. Wi-Fi: `nmtui`. Then `balaur-status`, `gh auth login` (Keys), and `ssh server`.

## Install the server

From the laptop, once it runs NixOS and `ssh server` works:

```sh
cd ~/Projects/balaur-os && git pull && nix run .#install-server
```

It builds the new system, copies the server's home directory, SSH host keys and `/etc/wireguard` to
`~/server-backup-DATE`, erases the disk, installs, and puts them back: `~/Vault.git`, the deploy keys and barec's
settings included. Of a fresh Debian, where the login is not `alex`, it keeps only the host keys and `/etc/wireguard`.
Anything else on the server is gone. It takes some minutes, and at the end `ssh server` works as before.

If it does not come back: OVHcloud's console, or its rescue mode, and the copy. Delete the copy when all is well.

## The tablet

An Android tablet cannot run NixOS. It runs [Nix-on-Droid](https://github.com/nix-community/nix-on-droid#readme) (from
F-Droid): Nix in a terminal, which builds `modules/hosts/tablet.nix`. That gives it this Helix, Yazi, git and SSH
configuration, the colours and the vault, so that it also works offline, with Go, Claude Code and barec. Once, in the app,
after its first start:

1. ```sh
   nix-on-droid switch --flake github:alexradunet/balaur-os#tablet
   ```
   Then close the terminal and open a new one.
2. ```sh
   ssh-keygen -t ed25519 -C alex@tablet     # with a passphrase
   ```
3. Put `~/.ssh/id_ed25519.pub` in `modules/ssh.nix` (Keys), and the server's address in `~/.ssh/config.d/server`, as on
   the laptop.

From then on `server` opens a terminal on the server, which goes on when the connection ends. To work offline:
`gh auth login`, then `gh repo clone alexradunet/balaur-os ~/Projects/balaur-os`; commit there, and push when there is a
connection.

Nothing reaches the tablet by itself: `balaur-apply` switches it to the newest `main`, and `balaur-apply PATH` to a
checkout. `nix-on-droid rollback` goes back. The other machines cannot build it whole, because its processor is another;
`nix flake check` builds the same programs and files for theirs.

`~/Vault` syncs there too (Vault, "For a new machine"), every 5 minutes while a terminal is open: there are no timers.
Before you close it, `vault-sync` does it at once.

Go needs no connection either, but for modules it has not fetched yet: `go mod init hello`, `hx main.go`, `go run .`, and
`go doc fmt.Printf` for the library. The agents do need one. Log in to `claude` once; barec gets its settings and key from
the vault, once that has been joined and a new terminal opened.

To learn Go from, the switch clones [learn-go-with-tests](https://github.com/quii/learn-go-with-tests), a book with its code,
and [GoBooks](https://github.com/dariubs/GoBooks), a list of books, to `~/Projects`, and installs the Go tour (`tour`). It
fetches each once and never updates it. How to begin with all of it is in `~/guide.md` there.
Before going offline, `go test ./...` once in the first: it compiles what the later ones reuse.

## Keys

Only the server takes SSH logins: keys only, never root, and only those in `modules/ssh.nix`. `~/.ssh/authorized_keys`
does not count.

| Key | Where | Opens |
| --- | --- | --- |
| `~/.ssh/id_ed25519` | laptop, and the tablet its own | the server |
| `~/.config/gh/hosts.yml` | laptop, and the server once logged in | the GitHub account: a token, from `gh auth login` |
| `~/.ssh/vault` | laptop, and the tablet its own | only the server's `Vault.git` |
| `~/.ssh/github-REPO` | server | pushing to that one repository (a deploy key) |

A new or replaced key: put the `.pub` in `modules/ssh.nix`, push, and `nixos-rebuild switch` on the server, where
`balaur-pull` waits for you with this. Keep a working login open until the new one is tried.

The server's address is not in this public repository but in `~/.ssh/config.d/server` on the laptop:

```
Host server
    HostName ADDRESS
    User alex
```

Git talks to GitHub over HTTPS. `gh` logs it in, once on each machine, without an SSH key; `workflow` is for changes to
`.github/workflows`:

```sh
gh auth login --hostname github.com --git-protocol https --web --scopes workflow
```

The token is in that file as plain text; `gh auth logout` takes it away here, and GitHub's settings (Applications) for
good. The laptop's disk is encrypted. The server faces the internet, and whoever gets into it has the token too: a
fine-grained one for only these repositories (`gh auth login --with-token`) opens less.

Pushing from the server needs no such login, but deploy keys: there, push to `github-balaur-os:alexradunet/balaur-os.git` or
`github-barec:alexradunet/barec-ai-harness.git`.

## Vault

`vault-sync` keeps `~/Vault` the same on both machines every 5 minutes, through `~/Vault.git` on the server. On a
conflict it stops and leaves a note in the inbox: `cd ~/Vault && git pull --rebase`. History is never rewritten. For a new
machine: `vault-sync key`, its key in `modules/ssh.nix`, then `vault-sync join alex@server`.

What stays out of git is in `modules/vault/gitignore`.

## barec

`Super+a` opens [barec](https://github.com/alexradunet/barec-ai-harness) in a window; on the server, `barec-window` does. It is an input of the flake: Nix
builds it from barec's `main`, runs its tests, and the nightly update brings its newest commit. Its settings
are made on the server, in `~/.config/barec/config.json`, and the vault carries them to the others, with the API key in
`~/Vault/.barec/env/`. That key is in the vault's history for good: revoke it at its provider if it leaks.

To build a change to barec: `nix build` in `~/Projects/barec-ai-harness`, which also runs its tests, or for a quick one
`go build -o build/barec ./cmd/barec` there. To try it on this
machine before it is pushed, add `--override-input barec ~/Projects/barec-ai-harness` to `nixos-rebuild`. What barec and Claude
Code know about these machines is in `modules/skills/`.

## Colours

Everything wears [Basm](https://github.com/alexradunet/basm-design-system). Its palette is in `modules/basm.nix`; the desktop and the lock screen show its dragon, with a
head for each machine. The nightly update leaves it alone: `nix flake update basm` brings a new version.

## Not managed here

SSH private keys, WireGuard, passwords, Wi-Fi networks, and what programs keep in the home directory.
