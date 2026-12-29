# Balaur OS: Alex's machines, on NixOS

One entity with many heads, like the balaur, the dragon of Romanian folk tales: this repository is the body, and each
machine is a head.

- **server**: headless, reached over SSH (an OVHcloud VPS).
- **laptop**: niri on its own hardware.
- **tablet**: Android with Nix-on-Droid, which is Nix in a terminal and no NixOS. All of it is `modules/hosts/tablet.nix`;
  of the features it has only `home.base`, and it names Claude Code, barec and the C compiler itself. No push reaches it:
  Alex runs `balaur-apply` there.

`hostname` says which one you are on. Unless Alex names another target, a request means the machine you are on.

## The dendritic pattern

Every `.nix` file in `modules/` is a flake-parts module, imported by itself (import-tree). So:

- **One file is one feature**, for every machine it concerns, and its path names the feature. A script or config file
  lies beside it.
- A feature adds to `nixos.base` (every machine), `nixos.pc` (the laptop) or `nixos.server`, and for the user's own files
  to `home.base`, `home.pc` or `home.server`. These merge. Don't add more names, or `enable` options: being there is on.
- What only one machine has is in `modules/hosts/NAME.nix`.
- What files share is an option of the top level, such as `config.balaur.user`. Never `specialArgs`, and no path imports
  between `.nix` files.
- Never hardcode the user: `config.balaur.user`.
- Prefer a NixOS or Home Manager option to a package, and a package to a script.

## Work

- `git add` new files: Nix does not see untracked ones.
- `nix fmt`; `nixos-rebuild build --flake .` builds without root; `nix flake check` builds both machines and, for this
  kind of processor, the tablet's programs and files.
- `nix build -L .#machines-test` starts both in VMs and tests logins, the vault, niri and the tools. Run it after a change
  to any of those.
- `sudo nixos-rebuild test --flake .` runs a change until the next boot, `switch` for good, `switch --rollback` goes back.
- `balaur-status` says how the machine is.
- `site/` is the website: plain files without a build step, published by a push. `basm.css`, `basm.js` and `fonts/` are copies
  from Basm: never edit them here, but in `site.css`. A new machine is a new head there too (`site/index.html`).

**A push to `main` changes every machine**, without anyone looking: `balaur-pull` switches to it as root within 15 minutes.
Push only when Alex asks, and only what has been built for both and works on the machine it was made on.

This repository is public, and so is everything Nix builds on a machine: no secrets, no addresses.

On the server use `sudo -n`. On the laptop sudo needs Alex's password: ask Alex to run the command. Before a change to
SSH, the firewall or the network, make sure that a key in `modules/ssh.nix` still gets in. A reboot, a new NixOS release
and the two installers (they erase a disk) only when Alex clearly asks for them.
