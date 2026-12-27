# `balaur-status` says how the machine is, `balaur-check` turns what is new in it into a note every morning,
# and `inbox` shows the notes. No AI, and nothing is changed.
{ config, ... }:
let
  inherit (config.balaur) user;
in
{
  nixos.base =
    { pkgs, ... }:
    {
      environment.systemPackages = [
        (pkgs.writeScriptBin "balaur-check" (builtins.readFile ./balaur-check))
        (pkgs.writeScriptBin "balaur-status" (builtins.readFile ./balaur-status))
        (pkgs.writeScriptBin "inbox" (builtins.readFile ./inbox))
      ];

      systemd.services.balaur-check = {
        description = "Leave a note about what needs attention";
        startAt = "09:00";
        path = [ "/run/current-system/sw" ];
        serviceConfig = {
          Type = "oneshot";
          User = user;
          ExecStart = "/run/current-system/sw/bin/balaur-check";
        };
      };
      systemd.timers.balaur-check.timerConfig.Persistent = true;
    };

  nixos.server.programs.bash.interactiveShellInit = ''
    balaur_inbox=$(inbox --count)
    [ -z "$balaur_inbox" ] || echo "inbox: $balaur_inbox unread"
    unset balaur_inbox
  '';
}
