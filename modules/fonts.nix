{
  nixos.pc =
    { pkgs, ... }:
    {
      fonts.packages = with pkgs; [
        bricolage-grotesque # Basm's: the bar, the launcher and the lock
        dejavu_fonts
        nerd-fonts.jetbrains-mono # the terminal's, with icons
        noto-fonts-color-emoji
      ];
    };
}
