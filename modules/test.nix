# Both machines, started together in VMs, doing what matters: logins, the vault, niri, the tools. And the programs of
# the tablet, which no VM can be.
#   nix build -L .#machines-test
{ config, ... }:
let
  inherit (config) hosts nixos;
  inherit (config.balaur) user;
in
{
  perSystem =
    { pkgs, self', ... }:
    let
      # Keys that nixpkgs publishes for tests, in place of the real ones.
      inherit (import "${pkgs.path}/nixos/tests/ssh-keys.nix" pkgs)
        snakeOilEd25519PrivateKey
        snakeOilEd25519PublicKey
        ;
      shell = pkgs.writeScriptBin "vault-git-shell" (builtins.readFile ./vault/vault-git-shell);
    in
    {
      packages.machines-test = pkgs.testers.runNixOSTest {
        name = "machines";
        node.pkgsReadOnly = false;

        nodes.server = {
          imports = [
            nixos.base
            hosts.server
          ];
          nixpkgs.hostPlatform = "x86_64-linux";
          users.users.${user}.openssh.authorizedKeys.keys = [ snakeOilEd25519PublicKey ];
          # eth1 is the network between the two, with an address from the test.
          systemd.network.networks."10-ethernet".matchConfig.Name = "eth0";
          # The laptop makes its vault key in the test, so the server cannot know it beforehand.
          environment.systemPackages = [ shell ];
          services.openssh.authorizedKeysFiles = [ "/etc/ssh/test-keys" ];
        };
        nodes.laptop = {
          imports = [
            nixos.base
            hosts.laptop
          ];
          nixpkgs.hostPlatform = "x86_64-linux";
          users.users.${user}.password = "test";
          # On eth1 nobody answers DHCP: NetworkManager would give up after 45 seconds and take the address from the test away.
          networking.networkmanager.unmanaged = [ "eth1" ];
          virtualisation = {
            memorySize = 3072; # dictation holds its model in memory
            qemu.options = [ "-vga none -device virtio-gpu-pci" ];
          };
        };

        testScript = ''
          def user(machine, command):
              return machine.succeed(f"su - ${user} -c '{command}'")

          start_all()
          server.wait_for_unit("sshd.service")
          laptop.wait_for_unit("multi-user.target")

          with subtest("only a key gets in, and never root"):
              laptop.succeed("install -d -m 700 -o ${user} -g users /home/${user}/.ssh")
              laptop.succeed("install -m 600 -o ${user} ${snakeOilEd25519PrivateKey} /home/${user}/.ssh/id_ed25519")
              ssh = "ssh -o StrictHostKeyChecking=accept-new -o BatchMode=yes"
              assert "wheel" in user(laptop, f"{ssh} ${user}@server id")
              user(laptop, f"{ssh} ${user}@server sudo -n true")
              laptop.fail(f"su - ${user} -c '{ssh} root@server true'")
              refused = laptop.fail(f"su - ${user} -c '{ssh} -o PubkeyAuthentication=no ${user}@server true 2>&1'")
              assert "(publickey)" in refused, refused

          with subtest("the firewall"):
              server.succeed("nc -l 8080 >/dev/null 2>&1 &")
              laptop.fail("nc -z -w 3 server 8080")
              server.fail("nc -z -w 3 laptop 22")

          with subtest("the vault, through a key that can do nothing else"):
              user(server, "cd Vault && git init -q -b main && echo hello > note.md")
              user(server, "vault-sync serve")
              key = user(laptop, "vault-sync key 2>/dev/null").strip()
              server.succeed(
                  f"echo 'restrict,command=\"${shell}/bin/vault-git-shell\" {key}' > /etc/ssh/test-keys"
              )
              laptop.fail("su - ${user} -c 'ssh -i .ssh/vault -o IdentitiesOnly=yes -o BatchMode=yes ${user}@server id'")
              user(laptop, "vault-sync join ${user}@server")
              assert "hello" in user(laptop, "cat Vault/note.md")
              user(laptop, "echo from-the-laptop > Vault/second.md")
              laptop.succeed("systemctl start vault-sync.service")
              server.succeed("systemctl start vault-sync.service")
              assert "from-the-laptop" in user(server, "cat Vault/second.md")

          with subtest("the tools"):
              for machine in server, laptop:
                  print(user(machine, "balaur-status"))
                  user(machine, "balaur-check")
                  user(machine, "inbox")
                  user(machine, "hc run --bg --no-parent --name main echo from-the-session && sleep 2 && pane read main | grep -x from-the-session && cat .ssh/config")
                  user(machine, "nvim --version && yazi --version && claude --version && jq --version && barec --version && go version")
                  user(machine, "test -e Vault/skills/balaur/SKILL.md && test -e Vault/skills/balaur/machine.md")
                  machine.succeed("jq . /etc/balaur/access.json")
                  assert "0 loaded" in machine.succeed("systemctl --failed")

          with subtest("the tablet's programs, with the vault"):
              laptop.succeed("install -d -o ${user} /tmp/tablet")
              tablet = "env HOME=/tmp/tablet PATH=${self'.checks.tablet}/programs/bin"
              user(laptop, f"{tablet} bash -n ${self'.checks.tablet}/home/home-files/.profile")
              user(laptop, f"{tablet} nvim --version && {tablet} inbox")
              user(laptop, f"{tablet} TERM=foot clear && {tablet} claude --version && {tablet} barec --version")
              user(laptop, f"cd /tmp/tablet && printf \"package main\\nimport _ \\\"net/http\\\"\\nfunc main() {{ println(42) }}\\n\" > a.go && {tablet} GOENV=${self'.checks.tablet}/home/home-files/.config/go/env go build a.go && ./a && {tablet} gopls version")
              key = user(laptop, f"{tablet} vault-sync key 2>/dev/null").strip()
              assert key.endswith("vault@tablet"), key
              server.succeed(
                  f"echo 'restrict,command=\"${shell}/bin/vault-git-shell\" {key}' >> /etc/ssh/test-keys"
              )
              user(laptop, f"{tablet} vault-sync join ${user}@server")
              user(laptop, f"echo from-the-tablet > /tmp/tablet/Vault/third.md && {tablet} vault-sync")
              server.succeed("systemctl start vault-sync.service")
              assert "from-the-tablet" in user(server, "cat Vault/third.md")

          with subtest("balaur-pull waits while the machine runs something that is not on main"):
              server.succeed("git init -q -b main /srv/balaur && cd /srv/balaur && git -c user.name=t -c user.email=t@t commit -q --allow-empty -m test")
              server.succeed("git config --global url./srv/balaur.insteadOf https://github.com/${config.balaur.repo}.git")
              print(server.succeed("systemctl start balaur-pull.service; journalctl -u balaur-pull -o cat"))
              server.succeed("grep \"the machine runs\" /var/lib/balaur/held")
              assert "balaur-pull waits" in user(server, "inbox")

          with subtest("a login on the laptop's first console becomes niri"):
              laptop.wait_until_tty_matches("1", "login: ")
              laptop.send_chars("${user}\n")
              laptop.wait_until_tty_matches("1", "Password: ")
              laptop.send_chars("test\n")
              laptop.wait_for_file("/run/user/1000/wayland-1")
              laptop.wait_until_succeeds("pgrep -u ${user} waybar && pgrep -u ${user} swaybg && pgrep -u ${user} swayidle")
              laptop.sleep(4)
              laptop.send_key("meta_l-ret")
              laptop.wait_until_succeeds("su - ${user} -c 'XDG_RUNTIME_DIR=/run/user/1000 hc ls --label balaur=term' | grep -F '\"address\"'") # foot itself ends at once without a screen
              laptop.succeed("systemctl --user -M ${user}@ is-active niri waybar swaybg swayidle sunsetr voxtype")
              laptop.wait_until_succeeds("su - ${user} -c 'XDG_RUNTIME_DIR=/run/user/1000 voxtype status' | grep idle")

          # On a console niri wants a real GPU, so above it has no screen. Inside another compositor it draws without one.
          with subtest("an agent can read, type and see on niri"):
              def screen(command, display="wayland-2"):
                  return user(laptop, f"export XDG_RUNTIME_DIR=/run/user/1000 WAYLAND_DISPLAY={display} NIRI_SOCKET=$(ls /run/user/1000/niri.{display}.*.sock); {command}")

              screen(
                  "systemd-run --user --unit=nested -E WLR_BACKENDS=headless -E WLR_RENDERER=pixman -E WLR_LIBINPUT_NO_DEVICES=1 ${pkgs.cage}/bin/cage -- niri",
                  "wayland-1",
              )
              laptop.wait_for_file("/run/user/1000/wayland-2")
              laptop.sleep(4)
              screen("niri msg action spawn -- waybar")
              screen("niri msg action spawn -- foot")
              laptop.sleep(6)
              windows = screen("niri msg --json windows")
              assert "\"foot\"" in windows, windows
              screen("wtype \"touch typed\" -k Return")
              laptop.wait_for_file("/home/${user}/typed")
              # The night light: on as it was, stronger, weaker, off, on. The bar's text tells. Only on a console does niri
              # let it colour a screen, so here it is given cage's.
              screen("systemctl --user stop sunsetr")
              screen("systemd-run --user --unit=light -E WAYLAND_DISPLAY=wayland-0 sunsetr")
              laptop.sleep(3)
              for command, shown in ("up", "50%"), ("up", "55%"), ("down", "50%"), ("toggle", "off"), ("toggle", "50%"):
                  screen(f"timeout 5 night {command}")
                  laptop.sleep(1)
                  bar = screen("timeout 2 night bar || true")
                  assert f"\"{shown}\"" in bar, bar
              # Terminals of `term`, here and on the server, read and filled by `pane`; closing one leaves it running.
              for app, args in ("foot\\.t[0-9]+", ""), ("foot\\.server\\.t[0-9]+", "server"):
                  screen(f"term {args}")
                  laptop.wait_until_succeeds(f"pgrep -u ${user} -f \"^foot -a {app} \"")
                  laptop.sleep(4)
                  assert "beside" in screen("pane")
                  screen("echo \"echo pasted-$((40+2))\" | pane paste")
                  assert "pasted-42" in screen("pane read")
              screen("niri msg action close-window")
              server.wait_until_fails("pgrep -u ${user} -f \"hc attach t[0-9]+$\"")
              server.succeed("su - ${user} -c 'XDG_RUNTIME_DIR=/run/user/1000 hc ls --label balaur=term' | grep -F '\"address\"'")
              laptop.wait_until_fails("pgrep -u ${user} -f \"^foot -a foot\\.server\\.\"") # --back leaves out what still has a window
              screen("term server --back")
              server.wait_until_succeeds("pgrep -u ${user} -f \"hc attach t[0-9]+$\"")
              screen("barec-window")
              laptop.wait_until_succeeds("pgrep -u ${user} -f \"hc attach barec$\" && su - ${user} -c 'XDG_RUNTIME_DIR=/run/user/1000 hc get barec'")
              screen("niri msg action spawn -- foot -a yazi yazi")
              laptop.wait_until_succeeds("pgrep -u ${user} -x \"yazi|.yazi-wrapped\"")
              # As a graphical program opens a text file: GLib has to find a terminal for Neovim.
              screen("niri msg action spawn -- ${pkgs.glib.bin}/bin/gio launch /etc/profiles/per-user/${user}/share/applications/nvim.desktop")
              laptop.wait_until_succeeds("pgrep -u ${user} -x \"nvim|.nvim-wrapped\"")
              for program, app in ("nmgui", "com.network.manager"), ("blueman-manager", "blueman-manager"):
                  screen(f"niri msg action spawn -- {program}")
                  laptop.wait_until_succeeds(f"su - ${user} -c 'NIRI_SOCKET=$(ls /run/user/1000/niri.wayland-2.*.sock) niri msg --json windows' | grep -F {app}")
              screen("wlrctl pointer move 10 10")
              screen("niri msg action screenshot-window --path /tmp/window.png")
              laptop.wait_for_file("/tmp/window.png")
              screen("niri msg action spawn -- fuzzel")
              laptop.sleep(3)
              screen("grim /tmp/niri.png")
              laptop.copy_from_machine("/tmp/niri.png")
              laptop.copy_from_machine("/tmp/window.png")
        '';
      };
    };
}
