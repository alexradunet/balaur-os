# niri, a scrolling window manager, with its bar, launcher, lock and terminal. Its keys: niri.kdl
{
  config,
  inputs,
  lib,
  ...
}:
let
  inherit (config.basm) colors fill terminal;
  # Every machine, also the tablet, which is no NixOS and so is not among `hosts`.
  heads = toString (
    lib.length (lib.attrNames (config.hosts // config.flake.nixOnDroidConfigurations))
  );
  icon = glyph: "<span color='#${colors.sun}' size='larger'>${glyph}</span>";
in
{
  nixos.pc =
    { pkgs, ... }:
    {
      programs.niri = {
        enable = true;
        useNautilus = false; # GTK's own file chooser does
      };
      services.gnome.gnome-keyring.enable = false; # nothing here keeps secrets in it
      # Where a program for the terminal, such as Neovim, opens when a graphical one starts it: GLib does not know foot.
      xdg.terminal-exec = {
        enable = true;
        settings.default = [ "foot.desktop" ];
      };
      environment.systemPackages = with pkgs; [
        brightnessctl
        grim
        playerctl
        pulseaudio # pactl, for `volume`
        slurp
        wl-clipboard
        wlrctl # the mouse, for agents
        wtype # the keyboard, for agents and the mouse's back button
        xwayland-satellite # niri starts it when an X11 program needs it
        (writeScriptBin "volume" (builtins.readFile ./volume))
      ];

      # A login on the first console becomes niri. exec: when niri ends, also by a crash, the console is back at
      # the login prompt, never at a shell behind a locked screen. -l: this is a login shell already; without it
      # niri-session starts another, which comes here again. For a login without niri, use another console:
      # Ctrl+Alt+F2.
      environment.loginShellInit = ''
        if [ "$(id -u)" -ge 1000 ] && [ "$(tty)" = /dev/tty1 ] && [ -z "''${WAYLAND_DISPLAY:-}" ]; then
          exec niri-session -l
        fi
      '';
    };

  home.pc =
    { lib, pkgs, ... }:
    let
      lock = "${lib.getExe pkgs.swaylock} -f";
      niri-config = pkgs.writeText "niri.kdl" (fill ./niri.kdl);

      # The desktop and the lock screen: the balaur, with a head for each machine. A narrower screen shows the middle of it.
      balaur =
        pkgs.runCommand "balaur.png"
          {
            nativeBuildInputs = [
              pkgs.librsvg
              pkgs.quickjs
            ];
          }
          ''
            qjs --include ${inputs.basm}/basm.js -e '
              const dragon = Basm.dragon({ heads: ${heads}, specs: true, colors: { cut: "#${colors.ground}" } });
              print(`<svg xmlns="http://www.w3.org/2000/svg" width="3440" height="1440">
                <rect width="3440" height="1440" fill="#${colors.ground}"/>
                ''${dragon.replace("<svg ", "<svg y=\"680\" width=\"3440\" height=\"760\" ")}
              </svg>`)' > balaur.svg
            rsvg-convert balaur.svg --output $out
          '';
    in
    {
      # Checked when it is built: niri would start with its defaults if there were a mistake in it.
      xdg.configFile."niri/config.kdl".source = pkgs.runCommand "niri.kdl" { } ''
        ${lib.getExe pkgs.niri} validate -c ${niri-config}
        cp ${niri-config} $out
      '';

      # The bar and the idle timer start and stop with niri.
      wayland.systemd.target = "niri.service";

      programs.waybar = {
        enable = true;
        systemd.enable = true;
        style = fill ./waybar.css;
        settings.main = {
          layer = "top";
          position = "top";
          modules-left = [ "niri/workspaces" ];
          modules-center = [ "niri/window" ];
          modules-right = [
            "custom/inbox"
            "custom/dictation"
            "network"
            "bluetooth"
            "custom/night"
            "pulseaudio"
            "battery"
            "tray"
            "clock"
          ];
          "niri/window".max-length = 80;
          # Notes that wait; nothing when there are none.
          "custom/inbox" = {
            exec = "/run/current-system/sw/bin/inbox --count";
            interval = 60;
            format = "<span size='larger'>󰚇</span>  {}";
          };
          # Speech to text: red while it listens. Click to start and stop.
          "custom/dictation" = {
            exec = "voxtype status --follow --format json";
            return-type = "json";
            format = "<span size='larger'>{icon}</span>";
            format-icons = {
              idle = "󰍬";
              recording = "󰍬";
              transcribing = "󰔟";
              stopped = "󰍭";
            };
            on-click = "voxtype record toggle";
          };
          # Click for the networks. Without one the icon stays, to click on.
          network = {
            format = "<span size='larger'>󰤮</span>";
            format-ethernet = icon "󰈀";
            format-wifi = "${icon "{icon}"}  {essid}";
            format-icons = [
              "󰤯"
              "󰤟"
              "󰤢"
              "󰤥"
              "󰤨"
            ];
            tooltip-format-wifi = "{essid} {signalStrength}%";
            on-click = "nmgui";
          };
          # Click for the devices.
          bluetooth = {
            format = icon "󰂯";
            format-connected = "${icon "󰂱"}  {device_alias}";
            format-off = "<span size='larger'>󰂲</span>";
            format-disabled = "<span size='larger'>󰂲</span>";
            format-no-controller = "";
            tooltip-format-connected = "{device_enumerate}";
            on-click = "blueman-manager";
          };
          # The icon is the output: speakers, headphones or monitor; its name is in the tooltip.
          # Click for the next output, right click to mute, wheel for louder and quieter.
          pulseaudio = {
            format = "${icon "{icon}"}  {volume}%";
            format-muted = "<span size='larger'>{icon}</span>  muted";
            format-icons.headphone = "󰋋";
            format-icons.hdmi = "󰍹";
            format-icons.default = [
              "󰕿"
              "󰖀"
              "󰕾"
            ];
            on-click = "volume next";
            on-click-right = "volume mute";
            on-scroll-up = "volume up";
            on-scroll-down = "volume down";
          };
          # The night light: click for on and off, wheel for stronger and weaker.
          "custom/night" = {
            exec = "night bar";
            return-type = "json";
            restart-interval = 5; # when the light itself starts again
            format = "{icon}  {text}";
            format-icons.on = icon "󰖔";
            format-icons.off = "<span size='larger'>󰖔</span>";
            tooltip = false;
            on-click = "night toggle";
            on-scroll-up = "night up";
            on-scroll-down = "night down";
          };
          battery = {
            format = "${icon "{icon}"}  {capacity}%";
            format-critical = "<span size='larger'>{icon}</span>  {capacity}%";
            format-charging = "${icon "󰂄"}  {capacity}%";
            format-icons = [
              "󰁺"
              "󰁻"
              "󰁼"
              "󰁽"
              "󰁾"
              "󰁿"
              "󰂀"
              "󰂁"
              "󰂂"
              "󰁹"
            ];
            states.critical = 15;
          };
          clock.format = "${icon "󰃭"}  {:%a %d %b  ${icon "󰥔"}  %H:%M}";
        };
      };

      # Not services.wbg: that leaves black bars on a screen of another shape.
      systemd.user.services.swaybg = {
        Unit = {
          Description = "The balaur behind the windows";
          PartOf = [ "niri.service" ];
          After = [ "niri.service" ];
        };
        Service = {
          ExecStart = "${lib.getExe pkgs.swaybg} --image ${balaur} --mode fill --color ${colors.ground}";
          Restart = "on-failure";
        };
        Install.WantedBy = [ "niri.service" ];
      };

      # Lock after 5 minutes and before sleep; screen off after 10. Any key or the mouse turns it on again.
      services.swayidle = {
        enable = true;
        timeouts = [
          {
            timeout = 300;
            command = lock;
          }
          {
            timeout = 600;
            command = "${lib.getExe pkgs.niri} msg action power-off-monitors";
          }
        ];
        events.before-sleep = lock;
      };

      # The ring shows while you type, above the balaur's heads.
      programs.swaylock = {
        enable = true;
        settings = {
          image = "${balaur}";
          scaling = "fill";
          color = colors.ground;
          font = "Bricolage Grotesque";
          indicator-y-position = 300;
          indicator-radius = 90;
          indicator-thickness = 16;
          line-uses-inside = true;
          separator-color = "00000000";
          inside-color = colors.slate;
          ring-color = colors.forest;
          text-color = colors.text;
          key-hl-color = colors.sun;
          bs-hl-color = colors.lavender;
          inside-ver-color = colors.forest;
          ring-ver-color = colors.sun;
          text-ver-color = colors.paper;
          inside-wrong-color = colors.carmine;
          ring-wrong-color = colors.carmine;
          text-wrong-color = colors.paper;
          inside-clear-color = colors.lavender;
          ring-clear-color = colors.lavender;
          text-clear-color = colors.ink;
          text-caps-lock-color = colors.sun;
        };
      };

      programs.fuzzel = {
        enable = true;
        settings = {
          main = {
            font = "Bricolage Grotesque:size=13:weight=semibold";
            terminal = "foot";
          };
          border = {
            width = 2;
            radius = 16;
          };
          colors = lib.mapAttrs (_: color: "${color}ff") {
            background = colors.slate;
            text = colors.text;
            prompt = colors.sun;
            placeholder = colors.stone;
            input = colors.text;
            match = colors.sun;
            selection = colors.sun;
            selection-text = colors.forest;
            selection-match = colors.carmine;
            border = colors.fern;
          };
        };
      };

      programs.foot = {
        enable = true;
        settings.main = {
          font = "JetBrainsMono Nerd Font:size=11";
          pad = "14x12"; # clear of the round corners
          selection-target = "both"; # what the mouse selects is copied, for Ctrl+v too
        };
        settings.colors-dark = {
          foreground = colors.text;
          background = colors.slate;
          cursor = "${colors.slate} ${colors.sun}";
          selection-foreground = colors.paper;
          selection-background = colors.forest;
          search-box-match = "${colors.forest} ${colors.sun}";
          search-box-no-match = "${colors.paper} ${colors.carmine}";
          jump-labels = "${colors.forest} ${colors.sun}";
          urls = colors.sun;
        }
        // lib.listToAttrs (
          lib.imap0 (
            i: lib.nameValuePair (if i < 8 then "regular${toString i}" else "bright${toString (i - 8)}")
          ) terminal
        );
      };
    };
}
