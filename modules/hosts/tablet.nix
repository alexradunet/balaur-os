# The tablet: Android, with Nix-on-Droid (github.com/nix-community/nix-on-droid), which is Nix in a terminal and no
# NixOS. So this is its whole configuration, and of the features it has those of `home.base`: Neovim, Go, Yazi, git, gh
# and the SSH configuration. What NixOS gives the others, such as Claude Code and barec, it names itself. It is a client
# of the server that can also write and build Go offline (README: The tablet):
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
      # Android calls every device localhost.
      hostScript =
        name: file:
        pkgs.writeScriptBin name (
          lib.replaceStrings [ "$(hostname)" ] [ "tablet" ] (builtins.readFile file)
        );

      # No cache has these two, so the tablet builds them. Without their tests, which the other machines run: Android
      # denies a build its pseudoterminals (nix.package below), and one failed test would stop the whole switch.
      claude-code =
        (pkgs.callPackage "${inputs.nixpkgs-unstable}/pkgs/by-name/cl/claude-code/package.nix" { })
        .overrideAttrs
          { doInstallCheck = false; };
      barec = inputs.barec.packages.${pkgs.stdenv.hostPlatform.system}.default.overrideAttrs {
        doCheck = false;
        preHook = cpWithoutMode;
      };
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
          ncurses # clear
          openssh
          procps
          util-linux

          claude-code
          barec
          (hostScript "barec-config" ../barec/barec-config)

          (script "inbox" ../status/inbox)
          (script "server" ./tablet/server)
          (script "vault-watch" ./tablet/vault-watch)
          (hostScript "vault-sync" ../vault/vault-sync)
          # Not what GitHub had an hour ago, which Nix remembers.
          (writeShellScriptBin "balaur-apply" ''
            exec nix-on-droid switch --option tarball-ttl 0 --flake "''${1:-github:${repo}}#tablet"
          '')
        ];
        etc."vault-sync.gitignore".source = ../vault/gitignore;
        etcBackupExtension = ".before-balaur";
        sessionVariables = {
          EDITOR = "nvim";
          VISUAL = "nvim";
          BAREC_HOST = "tablet"; # the folder of its sessions in the vault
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
        config = { lib, ... }: {
          imports = [ base ];
          # What every new terminal does; also Yazi's `y`.
          programs.bash = {
            enable = true;
            profileExtra = builtins.readFile ./tablet/profile.sh + builtins.readFile ../barec/barec.sh;
          };
          # To learn Go from, also offline: fetched once, and Alex's own from then on. Without a connection the switch goes
          # on, and the next one tries again.
          home.activation.learnGo = lib.hm.dag.entryAfter [ "linkGeneration" ] ''
            export GIT_SSL_CAINFO=${pkgs.cacert}/etc/ssl/certs/ca-bundle.crt SSL_CERT_FILE=${pkgs.cacert}/etc/ssl/certs/ca-bundle.crt
            later() { echo "$1 could not be fetched; the next balaur-apply tries again"; }
            clone() { # OWNER/REPO FOLDER
              [ -e "$2" ] || run ${pkgs.git}/bin/git clone --depth 1 "https://github.com/$1.git" "$2" || later "$1"
            }
            clone dariubs/GoBooks "$HOME/Projects/GoBooks"
            clone quii/learn-go-with-tests "$HOME/Projects/learn-go-with-tests"
            [ ! -e "$HOME/Projects/learn-go-with-tests/go.mod" ] ||
              run ${pkgs.go}/bin/go -C "$HOME/Projects/learn-go-with-tests" mod download || later "what learn-go-with-tests needs"

            # The Go tour, `tour`. Some of its exercises import golang.org/x/tour, which it looks for only there. What it is
            # built from is 400 MB, and goes again.
            clone golang/tour "$HOME/go/src/golang.org/x/tour"
            if [ ! -e "$HOME/go/bin/tour" ]; then
              modules=$(mktemp -d)
              GOMODCACHE=$modules run ${pkgs.go}/bin/go install -modcacherw golang.org/x/website/tour@latest || later "the Go tour"
              rm -rf "$modules"
            fi
          '';
          home.sessionPath = [ "$HOME/go/bin" ]; # what `go install` makes
          home.file = {
            ".termux/termux.properties".source = ./tablet/termux.properties;
            "Vault/skills/balaur/machine.md".source = ../skills/balaur/tablet.md;
            "guide.md".source = ./tablet/guide.md; # for Alex: how to begin
          };
        };
      };
    };

  # proot does not know the system call (fchmodat2) with which cp and tar give what they made its permissions: "No such
  # file or directory". So what the tablet has to build itself, because no cache has it, copies without them.
  cpWithoutMode = ''cp() { command cp --no-preserve=mode "$@"; }'';
  # Neovim's plugins are such: no cache has most of them for ARM. Nix itself unpacks their sources, without tar.
  overlay = _: prev: {
    vimPlugins = prev.vimPlugins.extend (
      _:
      lib.mapAttrs (
        _: plugin:
        if !(lib.isDerivation plugin && plugin ? overrideAttrs) then
          plugin
        else
          plugin.overrideAttrs (old: {
            preHook = cpWithoutMode;
            src =
              if
                lib.any (end: lib.hasSuffix end (old.src.url or "")) [
                  ".tar.gz"
                  ".zip"
                ]
              then
                fetchTarball {
                  inherit (old.src) url;
                  sha256 = old.src.outputHash;
                }
              else
                old.src;
          })
      )
    );
  };

  # Android's own processors are ARM. On x86 it is the same configuration, for the other machines to build and check.
  on =
    system: modules:
    inputs.nix-on-droid.lib.nixOnDroidConfiguration {
      pkgs = import inputs.nixpkgs {
        inherit system;
        config.allowUnfreePredicate = pkg: lib.getName pkg == "claude-code";
        overlays = [ overlay ];
      };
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
