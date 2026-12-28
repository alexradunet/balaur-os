{
  description = "Balaur OS: one NixOS configuration, a head for each of Alex's machines";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-26.11";
    nixpkgs-unstable = {
      url = "github:NixOS/nixpkgs/nixos-unstable";
      flake = false; # only its package of Claude Code
    };
    flake-parts = {
      url = "github:hercules-ci/flake-parts";
      inputs.nixpkgs-lib.follows = "nixpkgs";
    };
    import-tree.url = "github:vic/import-tree";
    home-manager = {
      url = "github:nix-community/home-manager/release-26.11";
      inputs.nixpkgs.follows = "nixpkgs";
    };
    barec = {
      url = "github:alexradunet/barec-ai-harness";
      inputs.nixpkgs.follows = "nixpkgs";
    };
    basm = {
      url = "github:alexradunet/basm-design-system";
      flake = false; # only its drawings
    };
    nix-on-droid = {
      url = "github:nix-community/nix-on-droid"; # the tablet
      inputs.nixpkgs.follows = "nixpkgs";
      inputs.home-manager.follows = "home-manager";
    };
    disko = {
      url = "github:nix-community/disko";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  # Every .nix file in modules/ is a module of this one configuration, and is imported by itself.
  outputs = inputs: inputs.flake-parts.lib.mkFlake { inherit inputs; } (inputs.import-tree ./modules);
}
