# Night light: less blue on every screen. Super+n turns it on and off, Super+Shift+] and [ make it stronger and weaker,
# and so does the mouse on the bar's moon. It stays as it was left, also after a reboot.
{
  nixos.pc =
    { pkgs, ... }:
    {
      environment.systemPackages = [
        pkgs.sunsetr
        (pkgs.writeScriptBin "night" (builtins.readFile ./night))
      ];
    };

  home.pc =
    { lib, pkgs, ... }:
    let
      light =
        temperature:
        (pkgs.formats.toml { }).generate "sunsetr.toml" {
          backend = "wayland";
          transition_mode = "static"; # by hand, not by the sun
          static_temp = temperature;
          static_gamma = 100;
          smoothing = false; # at once, like the volume
        };
    in
    {
      xdg.configFile."sunsetr/sunsetr.toml".source = light 6500; # off

      systemd.user.services.sunsetr = {
        Unit = {
          Description = "Night light";
          PartOf = [ "niri.service" ];
          After = [ "niri.service" ];
        };
        Service = {
          # On. `night` changes the strength in this file, so it is a copy, made once: a link to the store would be
          # replaced, and Home Manager would then refuse to put it back.
          ConfigurationDirectory = "sunsetr/presets/night";
          ExecStartPre = "${pkgs.coreutils}/bin/cp --update=none --no-preserve=mode ${light 4500} %E/sunsetr/presets/night/sunsetr.toml";
          ExecStart = lib.getExe pkgs.sunsetr;
          Restart = "on-failure";
          RestartSec = 5;
          TimeoutStopSec = 5; # while it waits for a first screen, it does not listen
        };
        Install.WantedBy = [ "niri.service" ];
      };
    };
}
