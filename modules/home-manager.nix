# The user's own files, built and switched together with the system.
{ config, inputs, ... }:
let
  inherit (config) balaur home;
in
{
  nixos.base = {
    imports = [ inputs.home-manager.nixosModules.home-manager ];
    home-manager = {
      useGlobalPkgs = true;
      useUserPackages = true;
      # A file already in the way is kept beside the new one, instead of stopping the switch.
      backupFileExtension = "before-nixos";
      users.${balaur.user}.imports = [ home.base ];
    };
  };
  nixos.pc.home-manager.users.${balaur.user}.imports = [ home.pc ];
  nixos.server.home-manager.users.${balaur.user}.imports = [ home.server ];

  home.base.home.stateVersion = "26.11"; # the release this began with; never raise it
}
