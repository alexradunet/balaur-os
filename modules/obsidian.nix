# Obsidian, for the wiki in ~/Vault (vault/vault.nix), which it knows from the start. Its settings are made in it and stay
# on this machine: the wiki's own .gitignore keeps .obsidian/ out of the sync.
{
  nixos.pc.nixpkgs.config.allowUnfreePackages = [ "obsidian" ];

  home.pc.programs.obsidian = {
    enable = true;
    vaults.wiki.target = "Vault/wiki";
  };
}
