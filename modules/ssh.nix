# Who gets in where. Only the server takes SSH logins, with these keys and no others: the ones in
# ~/.ssh/authorized_keys do not count, so a key is added or taken away here.
{ config, lib, ... }:
let
  inherit (config.balaur) user keys;
in
{
  options.balaur.keys = lib.genAttrs [ "login" "vault" ] (
    _:
    lib.mkOption {
      type = lib.types.listOf lib.types.str;
      default = [ ];
    }
  );

  config = {
    # Full logins, with sudo.
    balaur.keys.login = [
      "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIHVYb684gwNyrdYjDov2lOcZNKFUMlqVfi+QAG3Qkw09 alex@laptop"
      "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIHczzpsrF93T2us5chBsZ0nQHUgaKCc3Mj9xQ/GFQFI+ alex@tablet" # Nix-on-Droid
      "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIGnrj7mw+8+icxOb27v4V4vNEGhJQoclgl3n2q0b7xKj alex@phone" # Termux
      "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIFtW5kn1jHCKpH4KMLqbRDM1UNeNGcech9fuXvou8tw3 herdr-mobile" # Herdr on Android
      "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAILp/MschAJVBiM6Mr2lltRlNH+mn2GFYp2UfHMzkNXbr herdr-mobile" # Herdr on Android, second key
    ];
    # Only the git repository of ~/Vault (modules/vault).
    balaur.keys.vault = [
      "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIOu3De5UWp1PPC9Hd6AVshee51UXLEwCd9G3PEvN853Y vault@laptop"
      "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAID7dRJVf95jIcCXflzMvd4K11ZAQzPb3c8ZUxgqsglu8 vault@tablet" # Nix-on-Droid
    ];

    nixos.server = {
      services.openssh = {
        enable = true; # this also opens port 22
        authorizedKeysInHomedir = false;
        settings = {
          PermitRootLogin = "no";
          PasswordAuthentication = false;
          KbdInteractiveAuthentication = false;
          AllowGroups = [ "wheel" ];
          AllowTcpForwarding = "local";
          X11Forwarding = false;
        };
      };
      users.users.${user}.openssh.authorizedKeys.keys = keys.login;
      assertions = [
        {
          assertion = keys.login != [ ];
          message = "balaur.keys.login is empty: nobody could log in to the server";
        }
      ];
    };

    # Hosts that stay out of this public repository, such as `server`, go in files in ~/.ssh/config.d/.
    home.base.home.file.".ssh/config".text = "Include config.d/*\n";

    # The server pushes without a login of gh: one deploy key per repository.
    home.server.home.file.".ssh/config.d/github".text =
      lib.concatMapStrings
        (repo: ''
          Host github-${repo}
              HostName github.com
              User git
              IdentityFile ~/.ssh/github-${repo}
              IdentitiesOnly yes
        '')
        [
          "balaur-os"
          "barec"
        ];
  };
}
