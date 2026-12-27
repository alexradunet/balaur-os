# Every 15 minutes: switch to the newest commit on GitHub's main. `sudo balaur-pull` does it now. It never
# reboots, and it waits, and says why in the inbox, when
#   - the machine runs something that is not on main: somebody is trying a change here
#   - who gets in, sudo, the firewall or the network would change, which could lock you out
# Then look, and `sudo nixos-rebuild switch --flake ~/Projects/balaur-os`; after that it goes on by itself.
{ config, lib, ... }:
let
  inherit (config.balaur)
    user
    repo
    checkout
    keys
    ;
in
{
  nixos.base =
    { config, pkgs, ... }:
    let
      host = config.networking.hostName;
      home = config.users.users.${user}.home;

      balaur-pull = pkgs.writeShellApplication {
        name = "balaur-pull";
        runtimeInputs = with pkgs; [
          config.nix.package
          diffutils
          git
          util-linux
        ];
        text = ''
          [ "$(id -u)" -eq 0 ] || { echo "balaur-pull needs root: sudo balaur-pull" >&2; exit 1; }
          export HOME=/root GIT_TERMINAL_PROMPT=0
          state=/var/lib/balaur
          mkdir -p "$state"
          exec 9> "$state/lock"
          flock -n 9 || { echo "balaur-pull is already running."; exit 0; }

          g() { git --git-dir="$state/repo.git" "$@"; }
          as_user() { runuser -u ${user} -- env HOME=${home} PATH=/run/current-system/sw/bin "$@" 9>&-; }
          tell() { as_user balaur-check || true; }
          hold() {
            echo "Not applied: $1"
            if [ "$(cat "$state/held" 2>/dev/null)" != "$1" ]; then echo "$1" > "$state/held"; tell; fi
            exit 0
          }
          settled() { if [ -e "$state/held" ]; then rm "$state/held"; tell; fi; }

          # Root builds from its own clone: any program of the user's can write to the checkout.
          [ -d "$state/repo.git" ] || git init -q --bare "$state/repo.git"
          if ! g fetch -q --no-tags https://github.com/${repo}.git +refs/heads/main:refs/heads/main; then
            echo "GitHub cannot be reached; trying again later."; exit 0
          fi
          new=$(g rev-parse refs/heads/main)
          name=$(g log -1 --format='%h "%s"' "$new")

          # The checkout moves along when it is on main and clean.
          # shellcheck disable=SC2016
          as_user sh -c 'cd "$1" 2>/dev/null && [ "$(git symbolic-ref -q --short HEAD)" = main ] &&
            [ -z "$(git status --porcelain)" ] || exit 0
            git fetch -q origin && git merge -q --ff-only "$2" 2>/dev/null' sh ${home}/${checkout} "$new" || true

          now=$(nixos-version --configuration-revision 2>/dev/null) || now=""
          if [ "$now" = "$new" ]; then settled; exit 0; fi
          case $now in
            *-dirty)
              # Uncommitted when it was built. The trial is over once the checkout has nothing uncommitted.
              [ -z "$(as_user git -C ${home}/${checkout} status --porcelain 2>&1)" ] ||
                hold "the machine runs uncommitted changes"
              now=$(as_user git -C ${home}/${checkout} rev-parse HEAD) ;;
          esac
          if [ -n "$now" ] && ! g merge-base --is-ancestor "$now" "$new" 2>/dev/null; then
            hold "the machine runs a commit that is not on main"
          fi

          system=$(nix build --no-link --print-out-paths \
            "git+file://$state/repo.git?ref=main&rev=$new#nixosConfigurations.${host}.config.system.build.toplevel") ||
            hold "$name does not build (sudo balaur-pull shows why)"
          cmp -s /etc/balaur/access.json "$system/etc/balaur/access.json" ||
            hold "$name changes logins, sudo, the firewall or the network, so it waits for you (nixos-rebuild switch)"

          echo "Switching to $name."
          nix-env -p /nix/var/nix/profiles/system --set "$system"
          "$system/bin/switch-to-configuration" switch 9>&- ||
            hold "$name was switched to, but something did not start (balaur-status)"
          settled
          echo "Now at $name."
        '';
      };
    in
    {
      environment.systemPackages = [ balaur-pull ];

      # Everything that decides whether you can still get in, for balaur-pull to compare. No store paths: any
      # update changes those.
      environment.etc."balaur/access.json".text = builtins.toJSON {
        inherit keys;
        inherit (config.users.users.${user}) extraGroups;
        ssh = {
          inherit (config.services.openssh)
            enable
            ports
            settings
            extraConfig
            authorizedKeysInHomedir
            ;
        };
        sudo = {
          inherit (config.security.sudo) enable wheelNeedsPassword extraConfig;
        };
        firewall = {
          inherit (config.networking.firewall)
            enable
            allowedTCPPorts
            allowedUDPPorts
            allowedTCPPortRanges
            allowedUDPPortRanges
            interfaces
            extraInputRules
            ;
          nftables = config.networking.nftables.enable;
        };
        network = {
          inherit (config.networking) useDHCP useNetworkd;
          networkmanager = config.networking.networkmanager.enable;
          networkd = lib.mapAttrs (_: n: {
            inherit (n) matchConfig networkConfig;
          }) config.systemd.network.networks;
        };
      };

      systemd.services.balaur-pull = {
        description = "Switch to the newest commit of ${repo}";
        wants = [ "network-online.target" ];
        after = [ "network-online.target" ];
        startAt = "*:0/15";
        path = [ "/run/current-system/sw" ];
        # It switches the machine itself, so the switch must leave it alone.
        restartIfChanged = false;
        unitConfig.X-StopOnRemoval = false;
        serviceConfig = {
          Type = "oneshot";
          ExecStart = "/run/current-system/sw/bin/balaur-pull";
        };
      };
      systemd.timers.balaur-pull.timerConfig.RandomizedDelaySec = 60;
    };
}
