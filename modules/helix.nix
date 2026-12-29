# Helix (`hx`), the editor everywhere. Learn it: hx --tutor
{ config, ... }:
let
  inherit (config.basm) colors;
in
{
  nixos.base.environment.variables = {
    EDITOR = "hx";
    VISUAL = "hx";
  };

  home.base = { pkgs, ... }: {
    programs.helix = {
      enable = true;
      languages.language = [
        {
          name = "go";
          language-servers = [ "gopls" ]; # go.nix
          formatter.command = "${pkgs.gotools}/bin/goimports"; # on saving; it adds the imports too
          auto-format = true;
        }
      ];
      settings = {
        theme = "basm"; # below; the palette of niri and foot
        editor = {
          true-color = true; # the terminals used over SSH have it, but don't always announce it
          bufferline = "multiple";
          line-number = "relative";
          color-modes = true;
          cursor-shape = {
            insert = "bar";
            select = "underline";
          };
          indent-guides.render = true;
        };
      };

      themes.basm =
        let
          bold = fg: {
            inherit fg;
            modifiers = [ "bold" ];
          };
          block = fg: bg: { inherit fg bg; };
          wavy = color: {
            underline = {
              inherit color;
              style = "curl";
            };
          };
        in
        {
          palette = builtins.mapAttrs (_: color: "#${color}") colors;

          attribute = "petal";
          comment = {
            fg = "stone";
            modifiers = [ "italic" ];
          };
          constant = "rose";
          "constant.character.escape" = "mint";
          constructor = "mint";
          function = "sky";
          keyword = "sun";
          label = "lavender";
          namespace = "petal";
          operator = "muted";
          punctuation = "muted";
          special = "sun";
          string = "leaf";
          tag = "sun";
          type = "mint";
          variable = "text";
          "variable.builtin" = "rose";
          "variable.other.member" = "petal";
          "variable.parameter" = "petal";

          "markup.heading" = bold "sun";
          "markup.bold".modifiers = [ "bold" ];
          "markup.italic".modifiers = [ "italic" ];
          "markup.strikethrough".modifiers = [ "crossed_out" ];
          "markup.link.text" = "sky";
          "markup.link.url" = {
            fg = "leaf";
            modifiers = [ "underlined" ];
          };
          "markup.list" = "sun";
          "markup.quote" = "lavender";
          "markup.raw" = "mint";

          "diff.plus" = "leaf";
          "diff.minus" = "rose";
          "diff.delta" = "sun";

          "ui.background" = block "text" "slate";
          "ui.bufferline" = block "muted" "ground";
          "ui.bufferline.active" = block "forest" "sun";
          "ui.cursor" = block "slate" "muted";
          "ui.cursor.primary" = block "slate" "text";
          "ui.cursor.match" = bold "sun";
          "ui.cursorline.primary".bg = "moss";
          "ui.help" = block "text" "ground";
          "ui.highlight".bg = "moss";
          "ui.linenr" = "stone";
          "ui.linenr.selected" = bold "sun";
          "ui.menu" = block "text" "ground";
          "ui.menu.selected" = block "forest" "sun";
          "ui.menu.scroll" = block "stone" "ground";
          "ui.popup" = block "text" "ground";
          "ui.selection".bg = "moss";
          "ui.selection.primary".bg = "forest";
          "ui.statusline" = block "text" "ground";
          "ui.statusline.inactive" = block "stone" "ground";
          "ui.statusline.normal" = block "forest" "sun";
          "ui.statusline.insert" = block "paper" "carmine";
          "ui.statusline.select" = block "ink" "lavender";
          "ui.text" = "text";
          "ui.text.focus" = bold "sun";
          "ui.text.inactive" = "stone";
          "ui.virtual" = "moss";
          "ui.virtual.inlay-hint" = "stone";
          "ui.virtual.jump-label" = bold "sun";
          "ui.window" = "moss";

          error = "rose";
          warning = "sun";
          info = "sky";
          hint = "mint";
          "diagnostic.error" = wavy "rose";
          "diagnostic.warning" = wavy "sun";
          "diagnostic.info" = wavy "sky";
          "diagnostic.hint" = wavy "mint";
          "diagnostic.unnecessary".modifiers = [ "dim" ];
          "diagnostic.deprecated".modifiers = [ "crossed_out" ];
        };
    };
  };
}
