# Claude Code, as unstable nixpkgs has it: a release of NixOS stops getting new ones. Only its package file is from there;
# the libraries are this release's. It comes with the nightly update of flake.lock. Log in once per machine.
{ inputs, ... }:
{
  nixos.base =
    { lib, pkgs, ... }:
    {
      nixpkgs.config.allowUnfreePredicate = pkg: lib.getName pkg == "claude-code";
      environment.systemPackages = [
        (pkgs.callPackage "${inputs.nixpkgs-unstable}/pkgs/by-name/cl/claude-code/package.nix" { })
      ];
    };
}
