# What barec and Claude Code know about these machines. barec reads ~/Vault/skills; vault-sync leaves out
# skills/balaur*, because machine.md differs by machine.
{
  home.base.home.file = {
    "Vault/skills/balaur/SKILL.md".source = ./balaur/SKILL.md;
    "Vault/skills/balaur-change/SKILL.md".source = ./balaur-change/SKILL.md;
    "Vault/skills/balaur-panes/SKILL.md".source = ./balaur-panes/SKILL.md;
    ".claude/skills/balaur/SKILL.md".source = ./balaur/SKILL.md;
    ".claude/skills/balaur-change/SKILL.md".source = ./balaur-change/SKILL.md;
    ".claude/skills/balaur-panes/SKILL.md".source = ./balaur-panes/SKILL.md;
  };
  home.pc.home.file."Vault/skills/balaur/machine.md".source = ./balaur/laptop.md;
  home.server.home.file."Vault/skills/balaur/machine.md".source = ./balaur/server.md;
}
