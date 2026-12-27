# The facts that more than one file needs. This repository is public: no addresses, no secrets.
{ lib, ... }:
let
  fact =
    default:
    lib.mkOption {
      type = lib.types.str;
      inherit default;
    };
in
{
  options.balaur = {
    user = fact "alex";
    email = fact "alex@alexradu.net";
    repo = fact "alexradunet/balaur-os"; # on GitHub
    checkout = fact "Projects/balaur-os"; # below the home directory
  };
}
