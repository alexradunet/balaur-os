# Basm, Alex's design system (github.com/alexradunet/basm-design-system), for everything on the machines that has
# colours. Flat blocks: no gradients, no shadows. Forest text on sun, white on forest and carmine, ink on lavender.
# A new version of its drawings: nix flake update basm. The colours below are copied from its basm.css.
{ config, lib, ... }:
let
  inherit (config.basm) colors;
in
{
  options.basm = {
    colors = lib.mkOption {
      type = lib.types.attrsOf lib.types.str;
      description = "The palette, as RRGGBB.";
    };
    terminal = lib.mkOption {
      type = lib.types.listOf lib.types.str;
      description = "The 16 colours of a terminal, on slate.";
    };
    fill = lib.mkOption {
      type = lib.types.functionTo lib.types.str;
      description = "The text of a file, with each @NAME@ of the palette filled in.";
    };
  };

  config.basm = {
    colors = {
      sun = "FCB315";
      forest = "004F46";
      carmine = "A62C37";
      lavender = "C0A9B3";
      ink = "111314";
      paper = "FFFFFF";
      slate = "16302D"; # the surface: windows and tiles
      ground = "071413"; # what is behind them
      text = "FBF3DF";
      muted = "B9C6C1";

      # Not Basm's: carmine and forest are too dark to read as text on slate, and code needs more hues than four.
      moss = "2C4A46"; # slate, one step up: selections and lines
      fern = "2F7F70"; # forest, as a line: the active window
      stone = "7F958F"; # comments
      rose = "F08A92"; # carmine, as text
      leaf = "7CC5A6"; # forest, as text
      sky = "8DB9D6";
      mint = "86CFC6";
      petal = "DCC4CF"; # lavender, brighter
    };

    terminal = with colors; [
      moss
      rose
      leaf
      sun
      sky
      lavender
      mint
      muted
      stone
      "F7A8AE"
      "9BDCBF"
      "FFC94D"
      "ABCFE6"
      petal
      "A5E3DB"
      text
    ];

    fill =
      file:
      lib.replaceStrings (map (name: "@${name}@") (lib.attrNames colors)) (lib.attrValues colors) (
        builtins.readFile file
      );
  };

  # The consoles, before niri.
  config.nixos.pc.console.colors = [ colors.slate ] ++ lib.tail config.basm.terminal;
}
