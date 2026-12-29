# Go, the language Alex develops in, on every machine. Offline it builds whatever needs only the standard library, or
# modules that were fetched before (`go mod download`). `go doc fmt.Printf` is the manual.
{
  home.base =
    { pkgs, ... }:
    {
      programs.go = {
        enable = true;
        # Without C, of which there is no compiler here: `net` would ask for one. What does need C, such as
        # `go test -race`: CGO_ENABLED=1 nix shell nixpkgs#gcc -c go ...
        env.CGO_ENABLED = "0";
      };
      home.packages = [ pkgs.gopls ]; # what an editor knows about Go
    };
}
