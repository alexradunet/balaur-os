//! The agent loop: send the conversation, show the reply as it streams, run the tools it asks
//! for (through the hooks), send the results back, and repeat until the model is done.

use crate::ext::{self, Ext};
use crate::provider::{Event, Provider, Request};
use crate::session::Session;
use crate::tools;
use serde_json::{json, Value};
use std::io::{self, BufRead, Write};
use std::path::PathBuf;

const DIM: &str = "\x1b[2m";
const CYAN: &str = "\x1b[36m";
const RESET: &str = "\x1b[0m";

struct Change {
    message: Value,
    live: Vec<Value>,
    prompted: Vec<String>,
}

pub struct Agent {
    pub provider: Box<dyn Provider>,
    pub session: Session,
    pub ext_dirs: Vec<PathBuf>,
    pub cwd: PathBuf,
    exts: Vec<Ext>,
    /// The tools the model has right now: the session's first set, then every change logged.
    live: Vec<Value>,
    /// Extensions whose prompt.md the model has already been given.
    prompted: Vec<String>,
    /// Context from SessionStart hooks, attached to the next user message.
    pending: Vec<String>,
}

impl Agent {
    pub fn new(provider: Box<dyn Provider>, session: Session, ext_dirs: Vec<PathBuf>, cwd: PathBuf) -> Agent {
        let mut live = session.tools.clone();
        let mut prompted = prompt_names(&session.system);
        for m in session.messages.iter().filter(|m| m["role"] == "system") {
            for b in m["content"].as_array().into_iter().flatten() {
                match b["type"].as_str() {
                    Some("tool_addition") => {
                        let def = b["tool"]["definition"].clone();
                        live.retain(|t| t["name"] != def["name"]);
                        live.push(def);
                    }
                    Some("tool_removal") => live.retain(|t| t["name"] != b["tool"]["name"]),
                    Some("text") => prompted.extend(prompt_names(b["text"].as_str().unwrap_or(""))),
                    _ => {}
                }
            }
        }
        let exts = ext::scan(&ext_dirs);
        Agent { provider, session, ext_dirs, cwd, exts, live, prompted, pending: Vec::new() }
    }

    /// Runs the SessionStart hooks. Returns true when the last session ended mid-task (its
    /// last message is the user's side, such as tool results), so the caller continues it.
    pub fn start(&mut self) -> bool {
        let source = if self.session.messages.is_empty() { "startup" } else { "resume" };
        let payload = self.payload("SessionStart", json!({"source": source}));
        let o = ext::run_hooks(&self.exts, "SessionStart", None, &payload);
        self.pending.extend(o.context);
        self.session.messages.last().is_some_and(|m| m["role"] == "user")
    }

    pub fn user(&mut self, text: &str) -> Result<(), String> {
        self.exts = ext::scan(&self.ext_dirs);
        let payload = self.payload("UserPromptSubmit", json!({"prompt": text}));
        let o = ext::run_hooks(&self.exts, "UserPromptSubmit", None, &payload);
        if let Some(why) = o.block {
            println!("{DIM}[not sent: {why}]{RESET}");
            return Ok(());
        }
        let mut content = vec![json!({"type": "text", "text": text})];
        for c in self.pending.drain(..).chain(o.context) {
            content.push(json!({"type": "text", "text": format!("<extension-context>\n{c}\n</extension-context>")}));
        }
        self.session.push(json!({"role": "user", "content": content}))?;
        self.run_turn()
    }

    pub fn run_turn(&mut self) -> Result<(), String> {
        let (mut nudges, mut cutoffs) = (0, 0);
        loop {
            self.exts = ext::scan(&self.ext_dirs);
            let change = self.tool_changes();
            let reply = {
                // The change message is only logged once a reply has arrived: logged before a
                // failed request, it would sit in front of the next user message, an order the
                // API rejects and an append-only log could never repair.
                let mut messages = self.session.messages.clone();
                messages.extend(change.as_ref().map(|c| c.message.clone()));
                let req = Request { system: &self.session.system, tools: &self.session.tools, messages: &messages };
                let mut thinking = false;
                self.provider.send(&req, &mut |e| show(e, &mut thinking))?
            };
            println!("{RESET}");
            if let Some(c) = change {
                self.session.push(c.message)?;
                self.live = c.live;
                self.prompted = c.prompted;
            }
            let calls: Vec<Value> = reply.content.iter().filter(|b| b["type"] == "tool_use").cloned().collect();
            self.session.push(json!({"role": "assistant", "content": reply.content}))?;

            match reply.stop_reason.as_str() {
                "tool_use" => {
                    let results = self.run_tools(&calls, &reply.invalid_input);
                    self.session.push(json!({"role": "user", "content": results}))?;
                }
                // A reply cut off mid-call (max_tokens) or declined (refusal) never runs its
                // tools; each call is still answered, so the history stays valid.
                "max_tokens" | "refusal" | "model_context_window_exceeded" => {
                    let why = format!("not run: the reply stopped early ({}) before this call was complete", reply.stop_reason);
                    if !calls.is_empty() {
                        let results: Vec<Value> = calls.iter().map(|c| result(&c["id"], &why, true)).collect();
                        self.session.push(json!({"role": "user", "content": results}))?;
                        if reply.stop_reason == "max_tokens" && cutoffs < 2 {
                            cutoffs += 1;
                            continue;
                        }
                    }
                    println!("{DIM}[stopped: {}]{RESET}", reply.stop_reason);
                    return Ok(());
                }
                "pause_turn" => continue,
                _ => {
                    // end_turn: a Stop hook may send the model back to work, with its reason.
                    let payload = self.payload("Stop", json!({"stop_hook_active": nudges > 0}));
                    let o = ext::run_hooks(&self.exts, "Stop", None, &payload);
                    if let (Some(why), true) = (o.block, nudges < 3) {
                        nudges += 1;
                        self.session.push(json!({"role": "user", "content": [{"type": "text", "text": why}]}))?;
                        continue;
                    }
                    return Ok(());
                }
            }
        }
    }

    fn run_tools(&self, calls: &[Value], invalid: &[(String, String)]) -> Vec<Value> {
        let mut results = Vec::new();
        for call in calls {
            let (id, name) = (&call["id"], call["name"].as_str().unwrap_or(""));
            if let Some((_, raw)) = invalid.iter().find(|(i, _)| i == id) {
                results.push(result(id, &json!({"INVALID_JSON": raw}).to_string(), true));
                continue;
            }
            let owner = self.exts.iter().find(|e| e.tool.as_ref().is_some_and(|t| t["name"] == name));
            if name != "sh" && owner.is_none() {
                results.push(result(id, &format!("no tool named {name}"), true));
                continue;
            }
            let ext_info = owner.map(|e| json!({"name": e.name, "dir": e.dir})).unwrap_or(Value::Null);
            let mut payload = self.payload(
                "PreToolUse",
                json!({"tool_name": name, "tool_input": call["input"], "tool_use_id": id, "extension": ext_info}),
            );
            let pre = ext::run_hooks(&self.exts, "PreToolUse", Some(name), &payload);
            let input = pre.updated_input.clone().unwrap_or_else(|| call["input"].clone());
            println!("{CYAN}▸ {name}{RESET} {}", summary(name, &input));

            let allowed = match pre.decision.as_deref() {
                Some("allow") => true,
                Some("deny") => {
                    println!("{DIM}  blocked: {}{RESET}", pre.reason);
                    false
                }
                // "ask", or no hook decided at all: the core's default is to ask the person.
                _ => ask(if pre.reason.is_empty() { "No permission hook decided." } else { &pre.reason }),
            };
            let (mut text, mut is_error) = if !allowed {
                let why = if pre.decision.as_deref() == Some("deny") { pre.reason.clone() } else { "the person said no".into() };
                (format!("not run: {why}"), true)
            } else if name == "sh" {
                tools::sh(&input, &self.cwd)
            } else {
                ext::run_tool(owner.unwrap(), &input, &self.cwd, &self.session.path)
            };

            payload["hook_event_name"] = json!("PostToolUse");
            payload["tool_input"] = input;
            payload["tool_response"] = json!({"content": text, "is_error": is_error});
            let post = ext::run_hooks(&self.exts, "PostToolUse", Some(name), &payload);
            if let Some(why) = post.block {
                text = why;
                is_error = true;
            }
            for c in post.context {
                text.push_str(&format!("\n<extension-context>\n{c}\n</extension-context>"));
            }
            preview(&text);
            results.push(result(id, &text, is_error));
        }
        results
    }

    /// Before each request: tools added, changed or removed since the session began reach the
    /// model as a mid-conversation system message, which keeps the prompt cache (the tools[]
    /// list itself never changes during a session). New prompt.md files travel the same way.
    fn tool_changes(&self) -> Option<Change> {
        let mut wanted = vec![tools::sh_definition()];
        wanted.extend(self.exts.iter().filter_map(|e| e.tool.clone()));
        let mut prompted = self.prompted.clone();
        let mut blocks = Vec::new();
        for e in &self.exts {
            if let (Some(p), false) = (&e.prompt, prompted.contains(&e.name)) {
                blocks.push(json!({"type": "text", "text": prompt_section(&e.name, p)}));
                prompted.push(e.name.clone());
            }
        }
        for t in &wanted {
            if !self.live.contains(t) {
                blocks.push(json!({"type": "tool_addition", "tool": {"type": "tool_definition", "definition": t}}));
            }
        }
        for t in &self.live {
            if !wanted.iter().any(|w| w["name"] == t["name"]) {
                blocks.push(json!({"type": "tool_removal", "tool": {"type": "tool_reference", "name": t["name"]}}));
            }
        }
        if blocks.is_empty() {
            return None;
        }
        Some(Change { message: json!({"role": "system", "content": blocks}), live: wanted, prompted })
    }

    fn payload(&self, event: &str, extra: Value) -> Value {
        let mut p = json!({
            "hook_event_name": event,
            "session_id": self.session.path,
            "transcript_path": self.session.path,
            "cwd": self.cwd,
        });
        if let (Some(p), Some(e)) = (p.as_object_mut(), extra.as_object()) {
            p.extend(e.clone());
        }
        p
    }
}

/// The system prompt balaur starts a session with: its own instructions, then each extension's
/// prompt.md under a heading that names it.
pub fn system_prompt(base: &str, exts: &[Ext]) -> String {
    let mut s = base.trim_end().to_string();
    for e in exts {
        if let Some(p) = &e.prompt {
            s.push_str("\n\n");
            s.push_str(&prompt_section(&e.name, p));
        }
    }
    s
}

fn prompt_section(name: &str, text: &str) -> String {
    format!("## From the {name} extension\n\n{}", text.trim())
}

fn prompt_names(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|l| l.strip_prefix("## From the ")?.strip_suffix(" extension"))
        .map(str::to_string)
        .collect()
}

fn result(id: &Value, text: &str, is_error: bool) -> Value {
    json!({"type": "tool_result", "tool_use_id": id, "content": text, "is_error": is_error})
}

fn show(e: Event, thinking: &mut bool) {
    match e {
        Event::Thinking(t) => {
            if !*thinking {
                print!("{DIM}");
                *thinking = true;
            }
            print!("{t}");
        }
        Event::Text(t) => {
            if *thinking {
                print!("{RESET}\n");
                *thinking = false;
            }
            print!("{t}");
        }
    }
    let _ = io::stdout().flush();
}

fn summary(name: &str, input: &Value) -> String {
    let s = if name == "sh" { input["command"].as_str().unwrap_or("").to_string() } else { input.to_string() };
    let first: String = s.lines().next().unwrap_or("").chars().take(160).collect();
    if s.lines().count() > 1 || s.chars().count() > 160 { first + " …" } else { first }
}

fn preview(text: &str) {
    let lines: Vec<&str> = text.lines().collect();
    for l in lines.iter().take(6) {
        let l: String = l.chars().take(160).collect();
        println!("{DIM}  {l}{RESET}");
    }
    if lines.len() > 6 {
        println!("{DIM}  … {} more lines{RESET}", lines.len() - 6);
    }
}

/// Asks the person on the console. Anything but y or yes is a no.
fn ask(why: &str) -> bool {
    print!("{CYAN}? {why} Run it? [y/N] {RESET}");
    let _ = io::stdout().flush();
    let mut line = String::new();
    if io::stdin().lock().read_line(&mut line).unwrap_or(0) == 0 {
        return false;
    }
    matches!(line.trim().to_lowercase().as_str(), "y" | "yes")
}
