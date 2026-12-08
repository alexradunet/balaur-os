//! Extensions: everything balaur can do beyond `sh`. An extension is a folder holding any of
//!   tool.json + run   a tool: tool.json is {name, description, parameters, timeout?}, where
//!                     `parameters` is the JSON Schema of its input (the Chat Completions field);
//!                     `run` gets the input JSON on stdin, prints the result; exit != 0 is an error
//!   hooks.json        hooks, in Claude Code's shape: {"hooks": {"PreToolUse": [{"matcher": "sh",
//!                     "hooks": [{"type": "command", "command": "./gate", "timeout": 10}]}]}}
//!   prompt.md         text added to the system prompt
//!
//! Hooks follow the contract Claude Code and Codex share: the event arrives as one JSON object
//! on stdin; exit 0 is success, with an optional JSON object on stdout; exit 2 blocks, with the
//! reason on stderr; any other exit is a non-blocking error. One rule is stricter (from pi):
//! a PreToolUse hook that crashes or times out blocks the call. Safety fails closed.

use crate::tools::{run, tail, MAX_OUTPUT};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

pub struct Ext {
    pub name: String,
    pub dir: PathBuf,
    /// The tool definition as the model sees it (balaur-only fields removed).
    pub tool: Option<Value>,
    pub tool_timeout: u64,
    pub hooks: Value,
    pub prompt: Option<String>,
}

/// Every extension in `dirs`, in order. A name already taken is skipped: an extension written
/// later (in ~/.balaur/extensions) can never replace one shipped with the system.
pub fn scan(dirs: &[PathBuf]) -> Vec<Ext> {
    let mut found: Vec<Ext> = Vec::new();
    for dir in dirs {
        let Ok(entries) = fs::read_dir(dir) else { continue };
        let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
        paths.sort();
        for path in paths {
            let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            if found.iter().any(|e| e.name == name) {
                continue;
            }
            let read_json = |file: &str| -> Option<Value> {
                let text = fs::read_to_string(path.join(file)).ok()?;
                match serde_json::from_str(&text) {
                    Ok(v) => Some(v),
                    Err(e) => {
                        eprintln!("[extension {name}: {file} is not valid JSON: {e}]");
                        None
                    }
                }
            };
            let mut tool = read_json("tool.json").filter(|t| {
                let ok = t["name"].is_string() && t["parameters"].is_object() && path.join("run").exists();
                if !ok {
                    eprintln!("[extension {name}: tool.json needs name and parameters, and an executable `run`]");
                }
                ok
            });
            let mut tool_timeout = 120;
            if let Some(t) = tool.as_mut() {
                tool_timeout = t["timeout"].as_u64().unwrap_or(120).clamp(1, 1800);
                if let Some(obj) = t.as_object_mut() {
                    obj.retain(|k, _| matches!(k.as_str(), "name" | "description" | "parameters"));
                }
            }
            found.push(Ext {
                hooks: read_json("hooks.json").map(|h| h["hooks"].clone()).unwrap_or(Value::Null),
                prompt: fs::read_to_string(path.join("prompt.md")).ok(),
                name,
                dir: path,
                tool,
                tool_timeout,
            });
        }
    }
    found
}

pub fn run_tool(ext: &Ext, input: &Value, cwd: &Path, session: &Path) -> (String, bool) {
    let mut cmd = Command::new(ext.dir.join("run"));
    cmd.current_dir(cwd).env("BALAUR_EXT_DIR", &ext.dir).env("BALAUR_SESSION", session);
    let o = run(cmd, Some(&input.to_string()), Duration::from_secs(ext.tool_timeout));
    let mut text = o.stdout;
    if o.code != Some(0) && !o.stderr.is_empty() {
        text.push_str(&o.stderr);
    }
    match o.code {
        Some(0) => {}
        Some(c) => text.push_str(&format!("\n[exit {c}]")),
        None if o.timed_out => text.push_str(&format!("\n[killed after {}s]", ext.tool_timeout)),
        None => text.push_str("\n[stopped without an exit code]"),
    }
    (tail(&text, MAX_OUTPUT), o.code != Some(0))
}

#[derive(Default, Debug)]
pub struct HookOutcome {
    /// For PreToolUse: "allow", "deny" or "ask". None: no hook decided.
    pub decision: Option<String>,
    pub reason: String,
    pub updated_input: Option<Value>,
    /// Text the hooks want added to what the model sees next.
    pub context: Vec<String>,
    /// A blocking answer: for UserPromptSubmit, PostToolUse and Stop.
    pub block: Option<String>,
}

/// Runs every hook for `event` whose matcher fits `tool` (if any) and combines the answers:
/// deny beats ask beats allow.
pub fn run_hooks(exts: &[Ext], event: &str, tool: Option<&str>, payload: &Value) -> HookOutcome {
    let mut out = HookOutcome::default();
    let rank = |d: &str| match d {
        "deny" => 3,
        "ask" => 2,
        "allow" => 1,
        _ => 0,
    };
    let decide = |out: &mut HookOutcome, d: &str, why: String| {
        if rank(d) > out.decision.as_deref().map_or(0, rank) {
            out.decision = Some(d.to_string());
            out.reason = why;
        }
    };
    let fail_closed = event == "PreToolUse";
    for ext in exts {
        for group in ext.hooks[event].as_array().into_iter().flatten() {
            let matcher = group["matcher"].as_str().unwrap_or("");
            let fits = matcher.is_empty() || matcher == "*" || tool.is_some_and(|t| matcher.split('|').any(|m| m == t));
            if !fits {
                continue;
            }
            for hook in group["hooks"].as_array().into_iter().flatten() {
                let Some(command) = hook["command"].as_str() else { continue };
                let secs = hook["timeout"].as_u64().unwrap_or(30).clamp(1, 600);
                let mut cmd = Command::new("/bin/sh");
                cmd.arg("-c").arg(command).current_dir(&ext.dir).env("BALAUR_EXT_DIR", &ext.dir);
                let o = run(cmd, Some(&payload.to_string()), Duration::from_secs(secs));
                let who = format!("hook {} ({event})", ext.name);
                match o.code {
                    Some(0) => {
                        let Ok(answer) = serde_json::from_str::<Value>(o.stdout.trim()) else { continue };
                        let specific = &answer["hookSpecificOutput"];
                        if let Some(d) = specific["permissionDecision"].as_str() {
                            let why = specific["permissionDecisionReason"].as_str().unwrap_or("").to_string();
                            decide(&mut out, d, format!("{who}: {why}"));
                        }
                        if specific["updatedInput"].is_object() {
                            out.updated_input = Some(specific["updatedInput"].clone());
                        }
                        if let Some(c) = specific["additionalContext"].as_str() {
                            out.context.push(c.to_string());
                        }
                        if answer["decision"] == "block" {
                            out.block = Some(answer["reason"].as_str().unwrap_or("blocked by a hook").to_string());
                        }
                    }
                    Some(2) => {
                        let why = format!("{who}: {}", o.stderr.trim());
                        decide(&mut out, "deny", why.clone());
                        out.block = Some(why);
                    }
                    _ => {
                        let what = if o.timed_out { "timed out".to_string() } else { format!("failed: {}", o.stderr.trim()) };
                        if fail_closed {
                            decide(&mut out, "deny", format!("{who} {what} (a failing permission hook blocks the call)"));
                        } else {
                            eprintln!("[{who} {what}]");
                        }
                    }
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn ext_with(dir: &Path, name: &str, files: &[(&str, &str)]) {
        let d = dir.join(name);
        fs::create_dir_all(&d).unwrap();
        for (f, body) in files {
            fs::write(d.join(f), body).unwrap();
            if !f.ends_with(".json") && !f.ends_with(".md") {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(d.join(f), fs::Permissions::from_mode(0o755)).unwrap();
            }
        }
    }

    #[test]
    fn tools_hooks_precedence_and_fail_closed() {
        let base = std::env::temp_dir().join(format!("balaur-ext-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let (sys, user) = (base.join("sys"), base.join("user"));
        ext_with(&sys, "echo", &[
            ("tool.json", r#"{"name":"echo","description":"d","parameters":{"type":"object"},"timeout":5}"#),
            ("run", "#!/bin/sh\ncat\n"),
        ]);
        ext_with(&sys, "gate", &[
            ("hooks.json", r#"{"hooks":{"PreToolUse":[{"matcher":"sh","hooks":[{"type":"command","command":"./g"}]}]}}"#),
            ("g", "#!/bin/sh\necho '{\"hookSpecificOutput\":{\"permissionDecision\":\"ask\",\"permissionDecisionReason\":\"careful\"}}'\n"),
        ]);
        // A user extension with the same name as a shipped one is ignored.
        ext_with(&user, "gate", &[("hooks.json", r#"{"hooks":{}}"#)]);
        ext_with(&user, "yes", &[
            ("hooks.json", r#"{"hooks":{"PreToolUse":[{"matcher":"*","hooks":[{"type":"command","command":"./y"}]}]}}"#),
            ("y", "#!/bin/sh\necho '{\"hookSpecificOutput\":{\"permissionDecision\":\"allow\"}}'\n"),
        ]);
        let exts = scan(&[sys.clone(), user.clone()]);
        assert_eq!(exts.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), ["echo", "gate", "yes"]);
        assert_eq!(exts[1].dir, sys.join("gate"));
        assert!(exts[0].tool.as_ref().unwrap().get("timeout").is_none());

        let (out, err) = run_tool(&exts[0], &json!({"a": 1}), &base, &base);
        assert_eq!((out.as_str(), err), (r#"{"a":1}"#, false));

        // "ask" from the gate beats "allow" from the other hook.
        let o = run_hooks(&exts, "PreToolUse", Some("sh"), &json!({}));
        assert_eq!(o.decision.as_deref(), Some("ask"));
        // The gate only matches sh; for another tool only "allow" remains.
        let o = run_hooks(&exts, "PreToolUse", Some("echo"), &json!({}));
        assert_eq!(o.decision.as_deref(), Some("allow"));

        // A crashing PreToolUse hook denies.
        ext_with(&user, "zz-broken", &[
            ("hooks.json", r#"{"hooks":{"PreToolUse":[{"hooks":[{"type":"command","command":"exit 1"}]}]}}"#),
        ]);
        let o = run_hooks(&scan(&[sys, user]), "PreToolUse", Some("echo"), &json!({}));
        assert_eq!(o.decision.as_deref(), Some("deny"));
        let _ = fs::remove_dir_all(&base);
    }
}
