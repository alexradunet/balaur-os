# Herdr keeps terminals running when their window or the SSH connection goes: `hc` (herdr-core) on every machine, and
# on the laptop Herdr itself, a window of spaces, tabs and panes over the same terminals. `term` opens one in a window
# of niri, here or on the server; `pane` lets an AI read and fill the others; `clip` copies.
{ config, ... }:
let
  inherit (config.balaur) user;
in
{
  nixos.base =
    { pkgs, ... }:
    {
      environment.systemPackages = [
        pkgs.herdr-core
        (pkgs.writeScriptBin "clip" (builtins.readFile ./clip))
        (pkgs.writeScriptBin "pane" (builtins.readFile ./pane))
      ];
      # The core and its terminals are services of the user, which would otherwise go at the last logout.
      users.users.${user}.linger = true;
    };

  nixos.pc =
    { pkgs, ... }:
    {
      environment.systemPackages = [
        pkgs.herdr-desktop
        (pkgs.writeScriptBin "term" (builtins.readFile ./term))
      ];
    };
}
