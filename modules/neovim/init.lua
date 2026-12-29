-- Above this, neovim.nix sets `nix`: the folders of the plugins and the parsers, and Basm's colours.
local state = vim.fn.stdpath("state")
local c = {}
for name, color in pairs(nix.colors) do
  c[name] = "#" .. color
end

vim.g.mapleader = " "
vim.g.maplocalleader = "\\"
vim.g.lazyvim_json = state .. "/lazyvim.json" -- what LazyVim remembers

-- Copied text goes to the clipboard of the machine Alex sits at: without a desktop, through the terminal (OSC 52).
-- Pasting takes what Neovim copied last; the terminal's own paste brings the rest. Asking the terminal can hang.
if not vim.env.WAYLAND_DISPLAY then
  local osc52 = require("vim.ui.clipboard.osc52")
  local copied = { { "" }, "v" }
  local function copy(register)
    return function(lines, kind)
      copied = { lines, kind }
      osc52.copy(register)(lines)
    end
  end
  local function paste()
    return copied
  end
  vim.g.clipboard = {
    name = "the terminal",
    copy = { ["+"] = copy("+"), ["*"] = copy("*") },
    paste = { ["+"] = paste, ["*"] = paste },
  }
end
vim.api.nvim_create_autocmd("User", {
  pattern = "LazyVimOptions",
  callback = function()
    vim.opt.clipboard = "unnamedplus" -- also over SSH, where LazyVim leaves it out
  end,
})

local function mode(bg, fg)
  return {
    a = { fg = fg, bg = bg, gui = "bold" },
    b = { fg = c.text, bg = c.moss },
    c = { fg = c.muted, bg = c.ground },
  }
end

vim.opt.rtp:prepend(nix.plugins .. "/lazy.nvim")
require("lazy").setup({
  dev = { path = nix.plugins, patterns = { "github.com" } }, -- every plugin is there, and :Lazy leaves it alone
  lockfile = state .. "/lazy-lock.json",
  install = { missing = false },
  rocks = { enabled = false },
  change_detection = { enabled = false },
  spec = {
    {
      "LazyVim/LazyVim",
      import = "lazyvim.plugins",
      opts = { colorscheme = "basm", news = { lazyvim = false } },
    },
    { import = "lazyvim.plugins.extras.dap.core" },
    { import = "lazyvim.plugins.extras.test.core" },
    { import = "lazyvim.plugins.extras.lang.go" },

    -- Mason downloads programs that do not run on NixOS; the two colour schemes are not Basm.
    { "mason-org/mason.nvim", enabled = false },
    { "mason-org/mason-lspconfig.nvim", enabled = false },
    { "jay-babu/mason-nvim-dap.nvim", enabled = false },
    { "folke/tokyonight.nvim", enabled = false },
    { "catppuccin/nvim", name = "catppuccin", enabled = false },

    {
      "nvim-treesitter/nvim-treesitter",
      build = false,
      opts = function(_, opts)
        opts.install_dir = nix.parsers
        opts.ensure_installed = {}
      end,
    },
    {
      "neovim/nvim-lspconfig",
      opts = {
        servers = {
          lua_ls = { enabled = false },
        },
      },
    },
    -- gopls, which comes with Go (go.nix), does what LazyVim has golangci-lint and gofumpt for.
    {
      "mfussenegger/nvim-lint",
      opts = function(_, opts)
        opts.linters_by_ft.go = nil
      end,
    },
    {
      "stevearc/conform.nvim",
      opts = function(_, opts)
        opts.formatters_by_ft.go = { "goimports" }
      end,
    },
    {
      "nvim-neotest/neotest",
      opts = {
        adapters = {
          ["neotest-golang"] = { go_test_args = { "-v", "-count=1" } }, -- its own have -race, which needs a C compiler
        },
      },
    },
    {
      "nvim-lualine/lualine.nvim",
      opts = {
        options = {
          theme = {
            normal = mode(c.sun, c.forest),
            insert = mode(c.carmine, c.paper),
            visual = mode(c.lavender, c.ink),
            replace = mode(c.rose, c.ink),
            command = mode(c.forest, c.paper),
            terminal = mode(c.mint, c.ink),
            inactive = mode(c.moss, c.stone),
          },
        },
      },
    },
  },
})
