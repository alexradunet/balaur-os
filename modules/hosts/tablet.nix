# The tablet: Android, with Nix-on-Droid (github.com/nix-community/nix-on-droid), which is Nix in a terminal and no
# NixOS. So this is its whole configuration, and of the features it has those of `home.base`: Helix, Yazi, git, gh and
# the SSH configuration. It is a client of the server that can also edit offline (README: The tablet):
#   balaur-apply   switch to the newest main
#   server         a terminal on the server that connects again by itself
#   vault-sync     as on the others; vault-watch runs it, because there are no timers
{
  config,
  inputs,
  lib,
  ...
}:
let
  inherit (config.balaur) repo;
  inherit (config.basm) colors terminal;
  base = config.home.base;

  tablet =
    { pkgs, ... }:
    let
      script = name: file: pkgs.writeScriptBin name (builtins.readFile file);
    in
    {
      system.stateVersion = "24.05"; # the release this began with; never raise it
      time.timeZone = "Europe/Bucharest";
      nix = {
        extraOptions = "experimental-features = nix-command flakes";
        # The Nix that Nix-on-Droid begins with, 2.18. This nixpkgs has 2.35, which cannot build on Android: "getting
        # pseudoterminal attributes: Permission denied".
        package =
          inputs.nix-on-droid.inputs.nixpkgs-for-bootstrap.legacyPackages.${pkgs.stdenv.hostPlatform.system}.nix;
      };

      environment = {
        packages = with pkgs; [
          # Nix-on-Droid itself brings only bash, coreutils and Nix. The scripts here and git need these.
          diffutils
          findutils
          gawk
          gnugrep
          gnused
          jq
          openssh
          procps
          util-linux

          (script "inbox" ../status/inbox)
          (script "server" ./tablet/server)
          (script "vault-watch" ./tablet/vault-watch)
          # Android calls every device localhost.
          (writeScriptBin "vault-sync" (
            lib.replaceStrings [ "host=$(hostname)" ] [ "host=tablet" ] (builtins.readFile ../vault/vault-sync)
          ))
          # Not what GitHub had an hour ago, which Nix remembers.
          (writeShellScriptBin "balaur-apply" ''
            exec nix-on-droid switch --option tarball-ttl 0 --flake "''${1:-github:${repo}}#tablet"
          '')
        ];
        etc."vault-sync.gitignore".source = ../vault/gitignore;
        etcBackupExtension = ".before-balaur";
        sessionVariables = {
          EDITOR = "hx";
          VISUAL = "hx";
        };
        motd = null;
      };

      terminal = {
        font = "${pkgs.nerd-fonts.jetbrains-mono}/share/fonts/truetype/NerdFonts/JetBrainsMono/JetBrainsMonoNerdFont-Regular.ttf";
        colors = {
          foreground = "#${colors.text}";
          background = "#${colors.slate}";
          cursor = "#${colors.sun}";
        }
        // lib.listToAttrs (
          lib.imap0 (i: color: lib.nameValuePair "color${toString i}" "#${color}") terminal
        );
      };

      home-manager = {
        useGlobalPkgs = true;
        backupFileExtension = "before-balaur";
        config = {
          imports = [ base ];
          # What every new terminal does; also Yazi's `y`.
          programs.bash = {
            enable = true;
            profileExtra = builtins.readFile ./tablet/profile.sh;
          };
          home.file.".termux/termux.properties".source = ./tablet/termux.properties;
        };
      };
    };

  # Android's own processors are ARM. On x86 it is the same configuration, for the other machines to build and check.
  on =
    system: modules:
    inputs.nix-on-droid.lib.nixOnDroidConfiguration {
      pkgs = import inputs.nixpkgs { inherit system; };
      modules = [ tablet ] ++ modules;
    };
in
{
  flake.nixOnDroidConfigurations.tablet = on "aarch64-linux" [ ];

  # `nix flake check` builds its programs and its home directory. Not the whole of it, which names a program that is
  # only in the tablet's Nix store (proot). And there Nix asks Android who the user is; here there is nobody to ask.
  perSystem =
    { pkgs, system, ... }:
    let
      inherit
        (on system [
          {
            user.uid = 1000;
            user.gid = 1000;
          }
        ])
        config
        ;
    in
    {
      checks.tablet = pkgs.linkFarm "tablet" {
        programs = config.environment.path;
        home = config.home-manager.config.home.activationPackage;
        etc = config.build.etc;
      };
    };
}
