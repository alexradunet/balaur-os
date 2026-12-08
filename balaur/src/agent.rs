//! The agent loop: send the conversation, show the reply as it streams, run the tools it asks
//! for (through the hooks), send the results back, and repeat until the model is done.

use crate::chat::{self, Client, Event};
use crate::ext::{self, Ext};
use crate::session::{tool_calls, tool_message, Session};
use crate::tools;
use serde_json::{json, Value};
use std::io::{self, BufRead, Write};
use std::path::PathBuf;

const DIM: &str = "\x1b[2m";
const CYAN: &str = "\x1b[36m";
const RESET: &str = "\x1b[0m";

/// Logged before a prompt that would otherwise follow a tool result or another prompt (what an
/// interrupted turn leaves behind): some servers accept a prompt only after the model's turn.
const INTERRUPTED: &str = "(no reply: the turn was interrupted)";

pub struct Agent {
    pub client: Client,
    pub session: Session,
    /// balaur's own instructions (system.md); extensions' prompt.md files are added to them.
    base: &'static str,
    ext_dirs: Vec<PathBuf>,
    cwd: PathBuf,
    pub exts: Vec<Ext>,
    /// Context from SessionStart hooks, attached to the next user message.
    pending: Vec<String>,
    /// The prompt tokens the server reported for the previous request, and whether balaur has
    /// already warned that the count went down.
    read: Option<u64>,
    warned: bool,
}

impl Agent {
    pub fn new(client: Client, session: Session, base: &'static str, ext_dirs: Vec<PathBuf>, cwd: PathBuf) -> Agent {
        let exts = ext::scan(&ext_dirs);
        Agent { client, session, base, ext_dirs, cwd, exts, pending: Vec::new(), read: None, warned: false }
    }

    /// Runs the SessionStart hooks. Returns true when the last session ended mid-task (its
    /// last message is a prompt or a tool result the model hasn't answered), so the caller
    /// continues it.
    pub fn start(&mut self) -> bool {
        let source = if self.session.messages.is_empty() { "startup" } else { "resume" };
        let payload = self.payload("SessionStart", json!({"source": source}));
        let o = ext::run_hooks(&self.exts, "SessionStart", None, &payload);
        self.pending.extend(o.context);
        self.session.messages.last().is_some_and(|m| m["role"] == "user" || m["role"] == "tool")
    }

    pub fn user(&mut self, text: &str) -> Result<(), String> {
        self.exts = ext::scan(&self.ext_dirs);
        let payload = self.payload("UserPromptSubmit", json!({"prompt": text}));
        let o = ext::run_hooks(&self.exts, "UserPromptSubmit", None, &payload);
        if let Some(why) = o.block {
            println!("{DIM}[not sent: {why}]{RESET}");
            return Ok(());
        }
        let mut content = text.to_string();
        for c in self.pending.drain(..).chain(o.context) {
            content.push_str(&format!("\n\n<extension-context>\n{c}\n</extension-context>"));
        }
        if self.session.messages.last().is_some_and(|m| m["role"] != "assistant") {
            self.session.push(json!({"role": "assistant", "content": INTERRUPTED}))?;
        }
        self.session.push(json!({"role": "user", "content": content}))?;
        self.run_turn()
    }

    pub fn run_turn(&mut self) -> Result<(), String> {
        let (mut nudges, mut cutoffs) = (0, 0);
        loop {
            // The prompt and tools are rebuilt from the extensions before every request, so a
            // new or changed extension is live on the next one. They come out byte for byte the
            // same while nothing changes, which keeps a server's prompt cache useful.
            self.exts = ext::scan(&self.ext_dirs);
            let system = system_prompt(self.base, &self.exts);
            let mut tools = vec![tools::sh_definition()];
            tools.extend(self.exts.iter().filter_map(|e| e.tool.clone()));
            let history = chat::prepare(&self.session.messages, &self.session.origins, &self.client.profile);
            let mut thinking = false;
            let reply = self.client.send(&system, &tools, &history, &mut |e| show(e, &mut thinking))?;
            println!("{RESET}");
            if let Some(u) = &reply.usage {
                self.usage(u);
            }
            let calls: Vec<Value> = tool_calls(&reply.message).cloned().collect();
            self.session.push_reply(reply.message, self.client.profile.origin())?;

            match reply.finish.as_str() {
                "tool_calls" => self.run_tools(&calls)?,
                "stop" => {
                    // The model is done: a Stop hook may send it back to work, with its reason.
                    let payload = self.payload("Stop", json!({"stop_hook_active": nudges > 0}));
                    let o = ext::run_hooks(&self.exts, "Stop", None, &payload);
                    if let (Some(why), true) = (o.block, nudges < 3) {
                        nudges += 1;
                        self.session.push(json!({"role": "user", "content": why}))?;
                        continue;
                    }
                    return Ok(());
                }
                // The reply stopped early: cut off (length), filtered, or for a reason only the
                // server knows. Its tools never run, but each call is answered, so the history
                // stays valid. A reply cut off mid-call gets two more tries.
                why => {
                    let not_run = format!("not run: the reply stopped early ({why}) before this call was complete");
                    for c in &calls {
                        self.session.push(tool_message(&c["id"], &not_run))?;
                    }
                    if why == "length" && !calls.is_empty() && cutoffs < 2 {
                        cutoffs += 1;
                        continue;
                    }
                    println!("{DIM}[stopped: {why}]{RESET}");
                    return Ok(());
                }
            }
        }
    }

    /// Runs each call through the hooks and logs its result as soon as it exists, so a crash
    /// mid-way loses only the calls that hadn't finished.
    fn run_tools(&mut self, calls: &[Value]) -> Result<(), String> {
        for call in calls {
            let id = &call["id"];
            let name = call["function"]["name"].as_str().unwrap_or("");
            let raw = call["function"]["arguments"].as_str().unwrap_or("");
            let input = match serde_json::from_str::<Value>(raw) {
                Ok(v) if v.is_object() => v,
                _ => {
                    let why = format!("not run: the arguments are not a JSON object: {raw}");
                    self.session.push(tool_message(id, &why))?;
                    continue;
                }
            };
            let owner = self.exts.iter().find(|e| e.tool.as_ref().is_some_and(|t| t["name"] == name));
            if name != "sh" && owner.is_none() {
                self.session.push(tool_message(id, &format!("not run: there is no tool named {name}")))?;
                continue;
            }
            let ext_info = owner.map(|e| json!({"name": e.name, "dir": e.dir})).unwrap_or(Value::Null);
            let mut payload = self.payload(
                "PreToolUse",
                json!({"tool_name": name, "tool_input": input, "tool_use_id": id, "extension": ext_info}),
            );
            let pre = ext::run_hooks(&self.exts, "PreToolUse", Some(name), &payload);
            let input = pre.updated_input.clone().unwrap_or(input);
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
            // The model reads a failure from the text itself ("[exit 1]", "not run: ...");
            // is_error is for the PostToolUse hooks.
            let (mut text, is_error) = if !allowed {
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
            }
            for c in post.context {
                text.push_str(&format!("\n<extension-context>\n{c}\n</extension-context>"));
            }
            preview(&text);
            self.session.push(tool_message(id, &text))?;
        }
        Ok(())
    }

    /// Shows what the server read and wrote. The history only grows, so if the server reads
    /// fewer tokens than last time it is dropping messages to fit its context: warn once.
    fn usage(&mut self, u: &Value) {
        let Some(read) = u["prompt_tokens"].as_u64() else { return };
        let mut line = format!("read {read}");
        if let Some(w) = self.client.profile.context_window {
            line += &format!(" of {w}");
        }
        line += " tokens";
        if let Some(c) = u["prompt_tokens_details"]["cached_tokens"].as_u64().filter(|c| *c > 0) {
            line += &format!(" ({c} from cache)");
        }
        if let Some(w) = u["completion_tokens"].as_u64() {
            line += &format!(", wrote {w}");
        }
        println!("{DIM}[{line}]{RESET}");
        if self.read.is_some_and(|before| read < before) && !self.warned {
            self.warned = true;
            println!(
                "{DIM}[the server read fewer tokens than last time, though the conversation only grew: it is \
                 probably dropping old messages to fit its context window. Give it a bigger one, or start \
                 fresh with balaur --new]{RESET}"
            );
        }
        self.read = Some(read);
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

/// The system prompt: balaur's own instructions, then each extension's prompt.md under a
/// heading that names it.
pub fn system_prompt(base: &str, exts: &[Ext]) -> String {
    let mut s = base.trim_end().to_string();
    for e in exts {
        if let Some(p) = &e.prompt {
            s.push_str(&format!("\n\n## From the {} extension\n\n{}", e.name, p.trim()));
        }
    }
    s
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
