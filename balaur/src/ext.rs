//! Extensions: everything balaur can do beyond `sh`. An extension is a folder holding any of
//!   tool.json + run   a tool: tool.json is {name, description, parameters, timeout?}, where
//!                     `parameters` is the JSON Schema of its input (the Chat Completions field);
//!                     `run` gets the input JSON on stdin, prints the result; exit != 0 is an error
//!   hooks.json        hooks, in Claude Code's shape: {"hooks": {"PreToolUse": [{"matcher": "sh",
//!                     "hooks": [{"type": "command", "command": "./gate", "timeout": 10}]}]}}
//!   prompt.md         text added to the system prompt
//!   render            a renderer: it draws the model's replies, tool calls and results (render.rs)
//!
//! Hooks follow the contract Claude Code and Codex share: the event arrives as one JSON object
//! on stdin; exit 0 is success, with an optional JSON object on stdout; exit 2 blocks, with the
//! reason on stderr; any other exit is a non-blocking error. One rule is stricter (from pi):
//! a PreToolUse hook that crashes or times out blocks the call. Safety fails closed.
//! Every event says which model answers and how full its context is (`model`, `provider`,
//! `context_tokens`, `context_window`); ModelChange runs when the person changes the model.
//! Stop runs at every end of a turn, and says how it ended in `reason`: "stop" when the model
//! finished (only then can a block send it back to work), "error", "not_sent", or the reason a
//! reply stopped early. Notification runs when the person is asked about a call
//! (`notification_type` "permission_prompt") and again when they have answered
//! ("permission_answered"), with the question in `message`; what its hooks answer is not read.
//! skills/extensions.md is the contract as an extension's author reads it; keep the two in step.

use crate::console::clean;
use crate::tools::{self, run, End};
use serde_json::Value;
use std::fs;
use std::os::unix::fs::PermissionsExt;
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
    /// Whether the folder holds an executable `render` (render.rs).
    pub render: bool,
}

/// Every extension in `dirs`, in order. A name already taken is skipped: an extension written
/// later (in ~/.balaur/extensions) can never replace one shipped with the system. What is wrong
/// with an extension is added to `notes`, and that part of it is left out: one broken or
/// badly named tool must not make every request fail.
pub fn scan(dirs: &[PathBuf], notes: &mut Vec<String>) -> Vec<Ext> {
    let mut found: Vec<Ext> = Vec::new();
    for dir in dirs {
        let Ok(entries) = fs::read_dir(dir) else { continue };
        let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
        paths.sort();
        for path in paths {
            let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            // A folder starting with a dot (.git, .cargo) is never an extension.
            if name.starts_with('.') || found.iter().any(|e| e.name == name) {
                continue;
            }
            let mut read_json = |file: &str| -> Option<Value> {
                let text = fs::read_to_string(path.join(file)).ok()?;
                serde_json::from_str(&text).map_err(|e| notes.push(format!("extension {name}: {file} is not valid JSON: {e}"))).ok()
            };
            let (tool, hooks) = (read_json("tool.json"), read_json("hooks.json"));
            let mut tool = tool.filter(|t| match tool_problem(t, &path, &found) {
                Some(problem) => {
                    notes.push(format!("extension {name}: its tool is left out: {problem}"));
                    false
                }
                None => true,
            });
            let mut tool_timeout = 120;
            if let Some(t) = tool.as_mut() {
                tool_timeout = t["timeout"].as_u64().unwrap_or(120).clamp(1, 1800);
                if let Some(obj) = t.as_object_mut() {
                    obj.retain(|k, _| matches!(k.as_str(), "name" | "description" | "parameters"));
                }
            }
            found.push(Ext {
                hooks: hooks.map(|h| h["hooks"].clone()).unwrap_or(Value::Null),
                prompt: fs::read_to_string(path.join("prompt.md")).ok(),
                render: executable(&path.join("render")),
                name,
                dir: path,
                tool,
                tool_timeout,
            });
        }
    }
    found
}

/// Why a tool.json can't be offered to the model, if it can't. Servers accept only letters,
/// digits, `_` and `-` in a tool's name, and reject a request in which two tools share one.
fn tool_problem(tool: &Value, dir: &Path, found: &[Ext]) -> Option<String> {
    let Some(name) = tool["name"].as_str() else { return Some("tool.json needs a \"name\"".into()) };
    let valid = (1..=64).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    if !valid {
        return Some(format!("the name {name:?} must be 1 to 64 letters, digits, _ or -"));
    }
    if name == "sh" || found.iter().any(|e| e.tool.as_ref().is_some_and(|t| t["name"] == name)) {
        return Some(format!("the name {name:?} is already another tool's"));
    }
    if !tool["parameters"].is_object() {
        return Some("tool.json needs \"parameters\" (a JSON Schema object)".into());
    }
    (!executable(&dir.join("run"))).then(|| "it needs an executable file named run (chmod +x run)".into())
}

fn executable(file: &Path) -> bool {
    fs::metadata(file).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

pub fn run_tool(ext: &Ext, input: &Value, cwd: &Path, session: &Path) -> (String, bool) {
    let mut cmd = Command::new(ext.dir.join("run"));
    cmd.current_dir(tools::folder(cwd)).env("BALAUR_EXT_DIR", &ext.dir).env("BALAUR_SESSION", session);
    // A tool that succeeded keeps its stderr to itself; on failure the model gets it too.
    run(cmd, &input.to_string(), Duration::from_secs(ext.tool_timeout)).report(ext.tool_timeout, false)
}

#[derive(Default, Debug)]
pub struct HookOutcome {
    /// For PreToolUse: "allow", "deny" or "ask". None: no hook decided.
    pub decision: Option<String>,
    pub reason: String,
    /// For PreToolUse: the input a hook wants the tool to get instead. The caller asks the
    /// person again when this is set, since the decision was made on the original.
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
                let o = run(cmd, &payload.to_string(), Duration::from_secs(secs));
                let who = format!("hook {} ({event})", ext.name);
                match o.end {
                    End::Exit(0) => {
                        let Ok(answer) = serde_json::from_str::<Value>(o.stdout.trim()) else {
                            // Plain text from these two events is context for the model.
                            if matches!(event, "SessionStart" | "UserPromptSubmit") && !o.stdout.trim().is_empty() {
                                out.context.push(o.stdout.trim().to_string());
                            }
                            continue;
                        };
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
                            let why = answer["reason"].as_str().unwrap_or("blocked by a hook").to_string();
                            // The older way to refuse a tool call: it denies, like exit 2.
                            if fail_closed {
                                decide(&mut out, "deny", format!("{who}: {why}"));
                            }
                            out.block = Some(why);
                        }
                    }
                    End::Exit(2) => {
                        let why = format!("{who}: {}", o.stderr.trim());
                        decide(&mut out, "deny", why.clone());
                        out.block = Some(why);
                    }
                    _ => {
                        let what = match o.end {
                            End::TimedOut => "timed out".to_string(),
                            _ => format!("failed: {}", o.stderr.trim()),
                        };
                        if fail_closed {
                            decide(&mut out, "deny", format!("{who} {what} (a failing permission hook blocks the call; if one blocks every call, quit and start `balaur --safe`)"));
                        } else {
                            eprintln!("[{}]", clean(&format!("{who} {what}")));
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

    /// A fresh folder for one test.
    fn base(test: &str) -> PathBuf {
        let base = std::env::temp_dir().join(format!("balaur-ext-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        base
    }

    const ECHO: &str = r#"{"name":"echo","description":"d","parameters":{"type":"object"},"timeout":5}"#;
    const ASK: &str = "#!/bin/sh\necho '{\"hookSpecificOutput\":{\"permissionDecision\":\"ask\",\"permissionDecisionReason\":\"careful\"}}'\n";
    const ALLOW: &str = "#!/bin/sh\necho '{\"hookSpecificOutput\":{\"permissionDecision\":\"allow\"}}'\n";

    fn pre(matcher: &str, command: &str) -> String {
        format!(r#"{{"hooks":{{"PreToolUse":[{{"matcher":"{matcher}","hooks":[{{"type":"command","command":"{command}"}}]}}]}}}}"#)
    }

    #[test]
    fn tools_hooks_precedence_and_fail_closed() {
        let base = base("main");
        let (sys, user) = (base.join("sys"), base.join("user"));
        ext_with(&sys, "echo", &[("tool.json", ECHO), ("run", "#!/bin/sh\ncat\necho noise >&2\n")]);
        ext_with(&sys, "gate", &[("hooks.json", &pre("sh", "./g")), ("g", ASK)]);
        // A user extension with the same name as a shipped one is ignored.
        ext_with(&user, "gate", &[("hooks.json", r#"{"hooks":{}}"#)]);
        ext_with(&user, "yes", &[("hooks.json", &pre("*", "./y")), ("y", ALLOW)]);
        let mut notes = Vec::new();
        let exts = scan(&[sys.clone(), user.clone()], &mut notes);
        assert_eq!(exts.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), ["echo", "gate", "yes"]);
        assert_eq!(exts[1].dir, sys.join("gate"));
        assert!(exts[0].tool.as_ref().unwrap().get("timeout").is_none() && notes.is_empty());

        // A tool that succeeds keeps its stderr to itself.
        let (out, err) = run_tool(&exts[0], &json!({"a": 1}), &base, &base);
        assert_eq!((out.as_str(), err), (r#"{"a":1}"#, false));

        // "ask" from the gate beats "allow" from the other hook.
        let o = run_hooks(&exts, "PreToolUse", Some("sh"), &json!({}));
        assert_eq!(o.decision.as_deref(), Some("ask"));
        // The gate only matches sh; for another tool only "allow" remains.
        let o = run_hooks(&exts, "PreToolUse", Some("echo"), &json!({}));
        assert_eq!(o.decision.as_deref(), Some("allow"));

        // A crashing PreToolUse hook denies.
        ext_with(&user, "zz-broken", &[("hooks.json", r#"{"hooks":{"PreToolUse":[{"hooks":[{"type":"command","command":"exit 1"}]}]}}"#)]);
        let o = run_hooks(&scan(&[sys, user], &mut notes), "PreToolUse", Some("echo"), &json!({}));
        assert_eq!(o.decision.as_deref(), Some("deny"));
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn a_broken_or_badly_named_tool_is_left_out_not_fatal() {
        let base = base("names");
        let tool = |name: &str| format!(r#"{{"name":"{name}","description":"d","parameters":{{"type":"object"}}}}"#);
        ext_with(&base, "a-first", &[("tool.json", &tool("count")), ("run", "#!/bin/sh\n")]);
        ext_with(&base, "b-same-name", &[("tool.json", &tool("count")), ("run", "#!/bin/sh\n")]);
        ext_with(&base, "c-takes-sh", &[("tool.json", &tool("sh")), ("run", "#!/bin/sh\n")]);
        ext_with(&base, "d-bad-name", &[("tool.json", &tool("term.open")), ("run", "#!/bin/sh\n")]);
        ext_with(&base, "e-not-built", &[("tool.json", &tool("later"))]);
        ext_with(&base, "f-not-executable", &[("tool.json", &tool("plain")), ("run.md", "")]);
        fs::rename(base.join("f-not-executable/run.md"), base.join("f-not-executable/run")).unwrap();
        ext_with(&base, "g-bad-json", &[("hooks.json", "{")]);
        // Folders a build leaves beside extensions are not extensions.
        ext_with(&base, ".cargo", &[("tool.json", &tool("hidden")), ("run", "#!/bin/sh\n")]);

        let mut notes = Vec::new();
        let exts = scan(&[base.clone()], &mut notes);
        let tools: Vec<&str> = exts.iter().filter_map(|e| e.tool.as_ref()?["name"].as_str()).collect();
        assert_eq!(tools, ["count"], "{notes:?}");
        assert_eq!(exts.len(), 7, "each folder is still an extension, for its hooks and prompt");
        assert_eq!(notes.len(), 6, "{notes:?}");
        assert!(notes[0].contains("b-same-name") && notes[0].contains("already another tool's"));
        assert!(notes[2].contains("letters, digits") && notes[4].contains("chmod +x") && notes[5].contains("not valid JSON"));
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn every_way_a_hook_answers() {
        let base = base("answers");
        let hooks = |event: &str, command: &str| format!(r#"{{"hooks":{{"{event}":[{{"hooks":[{{"type":"command","command":"{command}"}}]}}]}}}}"#);
        let one = |name: &str, event: &str, script: &str| {
            let dir = base.join(name);
            ext_with(&dir, "x", &[("hooks.json", &hooks(event, "./h")), ("h", &format!("#!/bin/sh\n{script}\n"))]);
            let exts = scan(&[dir], &mut Vec::new());
            run_hooks(&exts, event, Some("sh"), &json!({"tool_input": {"command": "ls"}}))
        };
        // Exit 2 blocks, with stderr as the reason.
        let o = one("exit2", "PreToolUse", "echo no way >&2; exit 2");
        assert!(o.decision.as_deref() == Some("deny") && o.reason.ends_with("no way"));
        // The older answer blocks a tool call too.
        let o = one("block", "PreToolUse", r#"echo '{"decision":"block","reason":"old style"}'"#);
        assert!(o.decision.as_deref() == Some("deny") && o.reason.ends_with("old style"));
        // A new input and context for the model, both passed on to the caller.
        let o = one("rewrite", "PreToolUse", r#"echo '{"hookSpecificOutput":{"permissionDecision":"allow","updatedInput":{"command":"rm x"},"additionalContext":"note"}}'"#);
        assert_eq!((o.decision.as_deref(), o.updated_input, o.context), (Some("allow"), Some(json!({"command": "rm x"})), vec!["note".to_string()]));
        // The event arrives on stdin.
        let o = one("stdin", "PreToolUse", r#"jq -c '{hookSpecificOutput: {permissionDecision: "ask", permissionDecisionReason: .tool_input.command}}'"#);
        assert!(o.reason.ends_with("ls"), "{o:?}");
        // Plain text at the start of a session is context; elsewhere it is ignored.
        assert_eq!(one("text", "SessionStart", "echo remember this").context, ["remember this"]);
        assert!(one("text2", "PostToolUse", "echo ignored").context.is_empty());
        // Outside PreToolUse a failing hook is reported and ignored.
        assert!(one("fail", "Stop", "exit 1").block.is_none());
        // A PreToolUse hook that does not end in time refuses the call, like one that crashes.
        let slow = base.join("slow");
        ext_with(&slow, "x", &[("hooks.json", r#"{"hooks":{"PreToolUse":[{"hooks":[{"type":"command","command":"sleep 5","timeout":1}]}]}}"#)]);
        let o = run_hooks(&scan(&[slow], &mut Vec::new()), "PreToolUse", Some("sh"), &json!({}));
        assert!(o.decision.as_deref() == Some("deny") && o.reason.contains("timed out"), "{o:?}");
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn matchers_name_one_tool_several_or_all() {
        let base = base("matchers");
        ext_with(&base, "m", &[("hooks.json", &pre("sh|skill", "./y")), ("y", ALLOW)]);
        let exts = scan(&[base.clone()], &mut Vec::new());
        let decided = |tool: &str| run_hooks(&exts, "PreToolUse", Some(tool), &json!({})).decision;
        assert_eq!((decided("sh"), decided("skill"), decided("other")), (Some("allow".into()), Some("allow".into()), None));
        let _ = fs::remove_dir_all(&base);
    }
}
