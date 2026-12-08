description: How to write a balaur extension (a new tool, hooks, or prompt text). Load it before creating or changing one.

# Writing a balaur extension

Every capability beyond the `sh` tool is an extension. Write new ones in
`~/.balaur/extensions/<name>/`; the ones shipped with the system live in
`~/balaur-os/extensions/` and can't be replaced by a folder of the same name.
balaur rescans both folders before each request, so a new or changed extension
is live on the next turn. No restart is needed.

An extension folder may hold any of these:

## A tool: `tool.json` and an executable `run`

```json
{
  "name": "word_count",
  "description": "Count the words in a file. Call it when the person asks how long a text is.",
  "parameters": {
    "type": "object",
    "properties": { "path": { "type": "string", "description": "The file to count." } },
    "required": ["path"]
  },
  "timeout": 30
}
```

- Say in `description` *when* to call the tool, not only what it does.
- `parameters` is a JSON Schema for the input, the same field Chat Completions uses.
- `run` gets the tool input as one JSON object on stdin, runs in the session's
  working folder, and prints its result on stdout. Exit 0 is success; any other
  exit marks the result as an error: the model gets stderr and `[exit N]` too.
  `timeout` is in seconds (default 120). `BALAUR_EXT_DIR` points at the extension's
  folder.
- Read the input with `jq` (installed): `path=$(jq -r .path)`.
- Make it executable: `chmod +x run`.

## Hooks: `hooks.json`

```json
{
  "hooks": {
    "PreToolUse": [
      { "matcher": "sh", "hooks": [{ "type": "command", "command": "./check", "timeout": 10 }] }
    ]
  }
}
```

Events: `SessionStart`, `UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `Stop`.
`matcher` (tool events only) is a tool name, names joined by `|`, or `*`. The
command runs with `sh -c` inside the extension's folder.

The event arrives as one JSON object on stdin. Every event has `hook_event_name`,
`session_id`, `transcript_path` (the session's JSONL log) and `cwd`. Tool events add
`tool_name`, `tool_input`, `tool_use_id` and `extension` (`{name, dir}` of the tool's
owner, or null for `sh`); `PostToolUse` adds `tool_response` (`{content, is_error}`);
`UserPromptSubmit` adds `prompt`; `SessionStart` adds `source` (`startup` or `resume`).

Answer by exit code and, optionally, one JSON object on stdout:

- exit 0, no output: no opinion.
- exit 0 with JSON:
  - `{"hookSpecificOutput": {"permissionDecision": "allow" | "deny" | "ask",
    "permissionDecisionReason": "...", "updatedInput": {...}}}` (PreToolUse).
    When hooks disagree, deny beats ask beats allow. If no hook decides, the
    person is asked.
  - `{"hookSpecificOutput": {"additionalContext": "..."}}`: text added to what the
    model sees next.
  - `{"decision": "block", "reason": "..."}`: for UserPromptSubmit the prompt is not
    sent; for PostToolUse the reason replaces the result; for Stop the model keeps
    working with the reason as its next instruction (at most three times in a row).
- exit 2: block, with stderr as the reason.
- any other exit: logged and ignored, except in PreToolUse, where a failing or
  timed-out hook blocks the call. Safety fails closed.

This is the same contract Claude Code and Codex use, so their hook scripts mostly
work unchanged.

## Prompt text: `prompt.md`

Added to balaur's instructions under a heading naming the extension. Keep it to a
few lines; put longer guidance in a skill instead.

## Skills

A skill is a markdown file in `~/.balaur/skills/<name>.md` whose first line is
`description: ...`. The `skill` tool lists and loads them.

## Before you finish

1. Run the tool or hook by hand with a sample input:
   `echo '{"path":"README.md"}' | ~/.balaur/extensions/word_count/run`
2. Check the JSON files parse: `jq . tool.json`.
3. Tools from extensions you wrote are asked about each time by the permission gate,
   so the person sees each new tool before it runs.
