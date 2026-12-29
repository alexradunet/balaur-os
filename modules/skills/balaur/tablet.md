# The tablet

Android with Nix-on-Droid: Nix in a terminal, and **no NixOS**. `hostname` says `localhost`. What the skills say about
`nixos-rebuild`, `systemctl`, `journalctl` and `balaur-status` is for the other machines; none of them is here, nor are `hc`,
`pane` and `clip`.

- There is no root and no `sudo`, and there are no services or timers. Programs run through `proot`, which makes `/nix`
  appear where Android has none: what looks inside other programs (`gdb`, `strace`) or needs its own namespaces may fail.
- Everything it has is in `modules/hosts/tablet.nix`. `balaur-apply` switches to the newest `main`, `balaur-apply PATH` to
  a checkout, and `nix-on-droid rollback` goes back. Ask first. No other machine can try a change for this processor.
- It is often offline. `nix shell nixpkgs#NAME` needs a connection; `go` does not, but for modules it has not fetched yet.
- `~/Vault` syncs every 5 minutes while a terminal is open (`vault-watch`); `vault-sync` does it at once.
- `server` opens a terminal on the server.
