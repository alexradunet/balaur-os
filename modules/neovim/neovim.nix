# Neovim (`nvim`) with LazyVim, the editor everywhere, set up for Go. Learn it: nvim +Tutor. Space shows its keys.
#
# LazyVim would download its plugins, language servers and parsers. Here all of them are Nix's, pinned by flake.lock, so
# that they also work offline and go back with the system: a plugin is added below and in init.lua, not with :Lazy.
{ config, lib, ... }:
let
  inherit (config.basm) colors;
  lua = lib.generators.toLua { };
in
{
  nixos.base.environment.variables = {
    EDITOR = "nvim";
    VISUAL = "nvim";
  };

  home.base =
    { pkgs, ... }:
    let
      # Each by the name of its repository, which is how lazy.nvim looks for it.
      plugins = pkgs.linkFarm "neovim-plugins" (
        with pkgs.vimPlugins;
        {
          inherit LazyVim;
          "blink.cmp" = blink-cmp;
          "bufferline.nvim" = bufferline-nvim;
          "conform.nvim" = conform-nvim;
          "flash.nvim" = flash-nvim;
          "friendly-snippets" = friendly-snippets;
          "gitsigns.nvim" = gitsigns-nvim;
          "grug-far.nvim" = grug-far-nvim;
          "lazy.nvim" = lazy-nvim;
          "lazydev.nvim" = lazydev-nvim;
          "lualine.nvim" = lualine-nvim;
          "mini.ai" = mini-ai;
          "mini.icons" = mini-icons;
          "mini.pairs" = mini-pairs;
          "neotest" = neotest;
          "neotest-golang" = neotest-golang;
          "noice.nvim" = noice-nvim;
          "nui.nvim" = nui-nvim;
          "nvim-dap" = nvim-dap;
          "nvim-dap-go" = nvim-dap-go;
          "nvim-dap-ui" = nvim-dap-ui;
          "nvim-dap-virtual-text" = nvim-dap-virtual-text;
          "nvim-lint" = nvim-lint;
          "nvim-lspconfig" = nvim-lspconfig;
          "nvim-nio" = nvim-nio;
          "nvim-treesitter" = nvim-treesitter;
          "nvim-treesitter-textobjects" = nvim-treesitter-textobjects;
          "nvim-ts-autotag" = nvim-ts-autotag;
          "persistence.nvim" = persistence-nvim;
          "plenary.nvim" = plenary-nvim;
          "snacks.nvim" = snacks-nvim;
          "todo-comments.nvim" = todo-comments-nvim;
          "trouble.nvim" = trouble-nvim;
          "ts-comments.nvim" = ts-comments-nvim;
          "which-key.nvim" = which-key-nvim;
        }
      );

      # Colours and structure of the languages in Alex's repositories.
      languages = [
        "bash"
        "c"
        "cpp" # what a .h file is taken for
        "css"
        "diff"
        "go"
        "gomod"
        "gosum"
        "gowork"
        "html"
        "html_tags" # html's queries build on it
        "json"
        "kdl"
        "lua"
        "make"
        "markdown"
        "markdown_inline"
        "nix"
        "printf"
        "query"
        "regex" # noice's search
        "vim"
        "vimdoc"
        "yaml"
      ];
      parsers = pkgs.symlinkJoin {
        name = "neovim-parsers";
        paths = lib.concatMap (
          language:
          lib.optional (
            pkgs.vimPlugins.nvim-treesitter.parsers ? ${language}
          ) pkgs.vimPlugins.nvim-treesitter.parsers.${language}
          ++ [ pkgs.vimPlugins.nvim-treesitter.queries.${language} ]
        ) languages;
      };
    in
    {
      programs.neovim = {
        enable = true;
        withPython3 = false;
        withRuby = false;
        extraPackages = with pkgs; [
          delve # the debugger
          fd
          gotools # goimports, which formats on saving
          ripgrep
        ];
        initLua = ''
          local nix = ${
            lua {
              inherit colors;
              plugins = "${plugins}";
              parsers = "${parsers}";
            }
          }
          ${builtins.readFile ./init.lua}
        '';
      };
      xdg.configFile."nvim/colors/basm.lua".text = ''
        local c = ${lua (lib.mapAttrs (_: color: "#${color}") colors)}
        ${builtins.readFile ./basm.lua}
      '';

      # Git in a window of its own: `lazygit`, or Space g g in Neovim.
      programs.lazygit.enable = true;
    };
}
