-- Basm's colours for Neovim. Above this, neovim.nix sets `c`, the palette (basm.nix).
vim.cmd.highlight("clear")
vim.o.background = "dark"
vim.g.colors_name = "basm"

local groups = {
  Normal = { fg = c.text, bg = c.slate },
  NormalFloat = { fg = c.text, bg = c.ground },
  FloatBorder = { fg = c.fern, bg = c.ground },
  FloatTitle = { fg = c.sun, bg = c.ground, bold = true },
  Cursor = { fg = c.slate, bg = c.text },
  CursorLine = { bg = c.moss },
  CursorColumn = { bg = c.moss },
  ColorColumn = { bg = c.moss },
  CursorLineNr = { fg = c.sun, bold = true },
  LineNr = { fg = c.stone },
  SignColumn = { fg = c.stone },
  Folded = { fg = c.muted, bg = c.ground },
  FoldColumn = { fg = c.stone },
  WinSeparator = { fg = c.moss },
  StatusLine = { fg = c.text, bg = c.ground },
  StatusLineNC = { fg = c.stone, bg = c.ground },
  TabLine = { fg = c.muted, bg = c.ground },
  TabLineFill = { bg = c.ground },
  TabLineSel = { fg = c.forest, bg = c.sun },
  WinBar = { fg = c.muted, bold = true },
  WinBarNC = { fg = c.stone },
  Pmenu = { fg = c.text, bg = c.ground },
  PmenuSel = { fg = c.forest, bg = c.sun },
  PmenuSbar = { bg = c.ground },
  PmenuThumb = { bg = c.stone },
  Visual = { bg = c.forest },
  Search = { fg = c.ink, bg = c.lavender },
  CurSearch = { fg = c.forest, bg = c.sun },
  IncSearch = { link = "CurSearch" },
  Substitute = { fg = c.paper, bg = c.carmine },
  MatchParen = { fg = c.sun, bold = true },
  NonText = { fg = c.stone },
  Whitespace = { fg = c.moss },
  SpecialKey = { fg = c.stone },
  Conceal = { fg = c.stone },
  Directory = { fg = c.sky },
  Title = { fg = c.sun, bold = true },
  Question = { fg = c.mint },
  MoreMsg = { fg = c.mint },
  ModeMsg = { fg = c.muted },
  ErrorMsg = { fg = c.rose },
  WarningMsg = { fg = c.sun },
  QuickFixLine = { bg = c.moss, bold = true },

  Comment = { fg = c.stone, italic = true },
  Constant = { fg = c.rose },
  String = { fg = c.leaf },
  Character = { fg = c.leaf },
  Identifier = { fg = c.text },
  Function = { fg = c.sky },
  Statement = { fg = c.sun },
  Keyword = { fg = c.sun },
  Operator = { fg = c.muted },
  Delimiter = { fg = c.muted },
  PreProc = { fg = c.sun },
  Type = { fg = c.mint },
  Special = { fg = c.mint },
  Tag = { fg = c.sun },
  Label = { fg = c.lavender },
  Underlined = { fg = c.sky, underline = true },
  Error = { fg = c.rose },
  Todo = { fg = c.forest, bg = c.sun, bold = true },

  ["@variable"] = { fg = c.text },
  ["@variable.builtin"] = { fg = c.rose },
  ["@variable.parameter"] = { fg = c.petal },
  ["@variable.member"] = { fg = c.petal },
  ["@property"] = { fg = c.petal },
  ["@attribute"] = { fg = c.petal },
  ["@module"] = { fg = c.petal },
  ["@constructor"] = { fg = c.mint },
  ["@string.escape"] = { fg = c.mint },
  ["@tag"] = { fg = c.sun },
  ["@tag.attribute"] = { fg = c.petal },
  ["@markup.heading"] = { fg = c.sun, bold = true },
  ["@markup.strong"] = { bold = true },
  ["@markup.italic"] = { italic = true },
  ["@markup.strikethrough"] = { strikethrough = true },
  ["@markup.link.label"] = { fg = c.sky },
  ["@markup.link.url"] = { fg = c.leaf, underline = true },
  ["@markup.list"] = { fg = c.sun },
  ["@markup.quote"] = { fg = c.lavender },
  ["@markup.raw"] = { fg = c.mint },
  ["@lsp.type.macro"] = { fg = c.rose },
  ["@lsp.mod.deprecated"] = { strikethrough = true },
  LspReferenceText = { bg = c.moss },
  LspReferenceRead = { bg = c.moss },
  LspReferenceWrite = { bg = c.moss, bold = true },
  LspInlayHint = { fg = c.stone },
  LspSignatureActiveParameter = { fg = c.sun, bold = true },

  Added = { fg = c.leaf },
  Changed = { fg = c.sun },
  Removed = { fg = c.rose },
  DiffAdd = { bg = c.forest },
  DiffChange = { bg = c.moss },
  DiffDelete = { fg = c.rose, bg = c.ground },
  DiffText = { fg = c.forest, bg = c.sun },

  DiagnosticUnnecessary = { fg = c.stone },
  DiagnosticDeprecated = { strikethrough = true },

  FlashLabel = { fg = c.forest, bg = c.sun, bold = true },
  SnacksIndent = { fg = c.moss },
  SnacksIndentScope = { fg = c.fern },
  SnacksPickerDir = { fg = c.stone },
}
for name, color in pairs({ Error = c.rose, Warn = c.sun, Info = c.sky, Hint = c.mint, Ok = c.leaf }) do
  groups["Diagnostic" .. name] = { fg = color }
  groups["DiagnosticUnderline" .. name] = { sp = color, undercurl = true }
end
for name, group in pairs(groups) do
  vim.api.nvim_set_hl(0, name, group)
end

-- As terminal_color in the terminals themselves.
for i, color in ipairs({ c.moss, c.rose, c.leaf, c.sun, c.sky, c.lavender, c.mint, c.muted }) do
  vim.g["terminal_color_" .. (i - 1)] = color
  vim.g["terminal_color_" .. (i + 7)] = color
end
vim.g.terminal_color_8 = c.stone
vim.g.terminal_color_15 = c.text
