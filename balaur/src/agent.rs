//! The agent loop: send the conversation, show the reply as it streams, run the tools it asks
//! for (through the hooks), send the results back, and repeat until the model is done.

use crate::chat::{self, Client, Event};
use crate::console::{self, clean};
use crate::ext::{self, Ext};
use crate::render;
use crate::session::{tool_calls, tool_message, Session};
use crate::tmux::Pane;
use crate::tools;
use serde_json::{json, Value};
use std::io::{self, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

const DIM: &str = "\x1b[2m";
const CYAN: &str = "\x1b[36m";
const RESET: &str = "\x1b[0m";

/// Logged before a prompt that would otherwise follow a tool result or another prompt (what an
/// interrupted turn leaves behind): some servers accept a prompt only after the model's turn.
const INTERRUPTED: &str = "(no reply: the turn was interrupted)";

/// What the model is asked when the history is compacted.
const COMPACT: &str = "Write a summary of this conversation so far, for yourself: it will replace the \
    history, and you will continue from it with nothing else. Keep the person's goals and \
    preferences; decisions and why; exact paths, commands and names that matter; what was done \
    and checked; what is open, and the next step. Plain text, at most 600 words. Do not call tools.";

/// The doas rule that gives root without a password while yolo is on. A drop-in, read after
/// Alpine's own rules in /etc/doas.d, so it wins; it exists only while yolo is on.
pub const YOLO_RULE: &str = "/etc/doas.d/balaur-yolo.conf";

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
    /// The prompt tokens the server reported for the previous request, how long the system
    /// prompt and tools were then, and whether balaur has already warned that the count went down.
    read: Option<u64>,
    fixed: usize,
    warned: bool,
    /// What was already said about broken extensions: they are rescanned before every request,
    /// and each problem is worth saying once.
    noted: Vec<String>,
    /// Yolo, switched on by the person with /yolo: no tool call is asked about.
    pub yolo: bool,
    /// Whether an extension's renderer may draw: only when the output is a terminal.
    draws: bool,
    /// The renderer that failed last (its folder, and when a file in it last changed): it is
    /// left out until one changes, so a broken one is reported once.
    render_failed: Option<(PathBuf, Option<SystemTime>)>,
}

impl Agent {
    pub fn new(client: Client, session: Session, base: &'static str, ext_dirs: Vec<PathBuf>, cwd: PathBuf) -> Agent {
        let mut agent = Agent {
            client,
            session,
            base,
            ext_dirs,
            cwd,
            exts: Vec::new(),
            pending: Vec::new(),
            read: None,
            fixed: 0,
            warned: false,
            noted: Vec::new(),
            yolo: false,
            draws: io::stdout().is_terminal(),
            render_failed: None,
        };
        agent.rescan();
        agent
    }

    /// Reads the extensions from disk again, saying what is wrong with any of them once.
    fn rescan(&mut self) {
        let mut notes = Vec::new();
        self.exts = ext::scan(&self.ext_dirs, &mut notes);
        for note in notes {
            if !self.noted.contains(&note) {
                eprintln!("{DIM}[{}]{RESET}", clean(&note));
                self.noted.push(note);
            }
        }
    }

    /// The extension whose renderer draws now, by name and folder, if one does.
    fn renderer(&self) -> Option<(String, PathBuf)> {
        let ext = render::pick(&self.exts).filter(|_| self.draws)?;
        (self.render_failed.as_ref() != Some(&render::stamp(&ext.dir))).then(|| (ext.name.clone(), ext.dir.clone()))
    }

    /// Draws one piece (a tool call, a result) through the renderer. False when there is none
    /// or it failed: the caller then draws the piece plainly.
    fn draw(&mut self, event: Value) -> bool {
        let Some((name, dir)) = self.renderer() else { return false };
        let drawn = render::Stream::start(&dir, Box::new(io::stdout())).and_then(|stream| {
            stream.send(&event);
            stream.finish(render::PATIENCE)
        });
        match drawn {
            Some(last) => end_rendered(last),
            None => {
                println!("{RESET}");
                render_failed_note(&name);
                self.render_failed = Some(render::stamp(&dir));
            }
        }
        drawn.is_some()
    }

    /// Sends one request and draws the reply as it streams.
    fn request(&mut self, system: &str, tools: &[Value], history: &[Value]) -> Result<chat::Reply, chat::Error> {
        let renderer = self.renderer();
        let mut drawing = Drawing { renderer: renderer.clone(), stream: None, kept: Vec::new(), thinking: false };
        let reply = self.client.send(system, tools, history, &mut |e| drawing.event(e));
        if !drawing.end() {
            self.render_failed = renderer.map(|(_, dir)| render::stamp(&dir));
        }
        reply
    }

    /// Switches yolo on or off for the person, who typed /yolo or /yolo off. On, a doas rule
    /// gives root without a password: doas asks for the password once, to add it. Off, the rule
    /// is removed. Each change is committed in /etc, and the model is told with the next prompt.
    pub fn set_yolo(&mut self, on: bool) {
        let user = std::env::var("USER").unwrap_or_else(|_| "balaur".into());
        let command = if on {
            println!("{DIM}[yolo: every tool call runs without asking, and root needs no password.");
            println!(" doas asks for your password once, to add {YOLO_RULE}. /yolo off removes it.]{RESET}");
            format!(
                "doas sh -c 'umask 077 && echo \"permit nopass {user}\" > {YOLO_RULE} && etckeeper commit \"balaur: yolo on\" > /dev/null'"
            )
        } else {
            format!("doas sh -c 'rm -f {YOLO_RULE} && etckeeper commit \"balaur: yolo off\" > /dev/null'")
        };
        let (text, failed) = tools::sh(&json!({ "command": command }), &self.cwd);
        if failed {
            println!("{DIM}[yolo not changed: {}]{RESET}", clean(text.trim()));
            return;
        }
        self.yolo = on;
        self.pending.push(if on {
            "The person switched yolo on: every tool call runs without asking, and doas needs no password. Do the task without asking first, root included, and say what you did. Never add or remove the yolo rule yourself: only the person switches yolo.".into()
        } else {
            "The person switched yolo off: doas asks for the password again, and the usual questions are back. Ask before the changes your instructions name.".into()
        });
        println!("{DIM}[yolo {}]{RESET}", if on { "on" } else { "off" });
    }

    /// Whether the last request used 80% or more of the context window, when the provider
    /// profile says how big it is. A history of a few messages is not compacted again: right
    /// after a compaction it is the summary itself, and compacting it would repeat forever.
    fn near_full(&self) -> bool {
        self.session.messages.len() > 4
            && matches!((self.read, self.client.profile.context_window), (Some(r), Some(w)) if r * 5 >= w * 4)
    }

    /// Asks the model for a summary of the history and puts it in the history's place (typed
    /// as /compact, or when the context is nearly full). The session file keeps everything.
    pub fn compact(&mut self) -> Result<(), String> {
        if self.session.messages.len() < 3 {
            println!("{DIM}[nothing to compact yet]{RESET}");
            return Ok(());
        }
        let system = system_prompt(self.base, &self.exts);
        let mut tools = vec![tools::sh_definition()];
        tools.extend(self.exts.iter().filter_map(|e| e.tool.clone()));
        let mut history = chat::prepare(&self.session.messages, &self.session.origins, &self.client.profile);
        if history.last().is_some_and(|m| m["role"] != "assistant") {
            history.push(json!({"role": "assistant", "content": INTERRUPTED}));
        }
        history.push(json!({"role": "user", "content": COMPACT}));
        println!("{DIM}[compacting: the summary below replaces the history]{RESET}");
        let reply = self.request(&system, &tools, &history)?;
        let summary = chat::text(&reply.message).trim().to_string();
        if summary.is_empty() {
            return Err("the model gave no summary; nothing was changed".into());
        }
        let before = self.session.messages.len();
        self.session.compact(&summary)?;
        (self.read, self.warned) = (None, false);
        println!("{DIM}[compacted {before} messages into one summary; the whole log stays in {}]{RESET}", self.session.path.display());
        Ok(())
    }

    /// Runs one task as a sub-agent (`--task`): the task is the person's message, and the
    /// text of the last reply is the answer.
    pub fn task(&mut self, text: &str) -> Result<String, String> {
        self.user(text)?;
        let last = self.session.messages.iter().rev().find(|m| m["role"] == "assistant");
        Ok(last.map(chat::text).unwrap_or_default().trim().to_string())
    }

    /// Runs what the person typed after `$`, on the terminal itself, and tells the model with
    /// the next prompt what it left on the screen. `$` alone is a shell, until the person
    /// leaves it. No hook is asked: the person typed it. Where the command ended (`$ cd src`)
    /// is the session's working folder from then on, for the person and for the model's tools.
    pub fn shell(&mut self, command: &str) {
        let on_terminal = io::stdin().is_terminal() && io::stdout().is_terminal();
        let Some(ran) = run_for_person(command, &self.cwd, &self.session.path.with_extension("folder"), on_terminal) else { return };
        self.pending.push(ran.context);
        if let Some(folder) = ran.folder.filter(|f| f.is_dir() && *f != self.cwd) {
            println!("{DIM}[working folder: {}]{RESET}", clean(&folder.display().to_string()));
            self.pending.push(format!(
                "The person moved the session's working folder to {}: your sh calls and tools run there from now on.",
                folder.display()
            ));
            self.cwd = folder;
        }
    }

    /// Runs the SessionStart hooks. Returns true when the last session ended mid-turn: its last
    /// message is a prompt or a tool result the model never answered. balaur does not go on by
    /// itself (the person may have stopped it on purpose); the next prompt picks it up.
    pub fn start(&mut self) -> bool {
        let source = if self.session.messages.is_empty() { "startup" } else { "resume" };
        let payload = self.payload("SessionStart", json!({"source": source}));
        let o = ext::run_hooks(&self.exts, "SessionStart", None, &payload);
        self.pending.extend(o.context);
        self.session.messages.last().is_some_and(|m| m["role"] == "user" || m["role"] == "tool")
    }

    pub fn user(&mut self, text: &str) -> Result<(), String> {
        self.rescan();
        let payload = self.payload("UserPromptSubmit", json!({"prompt": text}));
        let o = ext::run_hooks(&self.exts, "UserPromptSubmit", None, &payload);
        if let Some(why) = o.block {
            println!("{DIM}[not sent: {}]{RESET}", clean(&why));
            return Ok(());
        }
        if self.near_full() {
            println!("{DIM}[the context window is 80% full: compacting before this message]{RESET}");
            if let Err(e) = self.compact() {
                println!("{DIM}[not compacted: {}]{RESET}", clean(&e));
            }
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
            self.rescan();
            let system = system_prompt(self.base, &self.exts);
            let mut tools = vec![tools::sh_definition()];
            tools.extend(self.exts.iter().filter_map(|e| e.tool.clone()));
            let fixed = system.len() + tools.iter().map(|t| t.to_string().len()).sum::<usize>();
            let history = chat::prepare(&self.session.messages, &self.session.origins, &self.client.profile);
            let reply = self.request(&system, &tools, &history)?;
            if let Some(u) = &reply.usage {
                self.usage(u, fixed);
            }
            let calls: Vec<Value> = tool_calls(&reply.message).cloned().collect();
            self.session.push_reply(reply.message, self.client.profile.origin())?;

            match reply.finish.as_str() {
                "tool_calls" => self.run_tools(&calls)?,
                "stop" => {
                    // The model is done: a Stop hook may send it back to work, with its reason.
                    let payload = self.payload("Stop", json!({"stop_hook_active": nudges > 0}));
                    let o = ext::run_hooks(&self.exts, "Stop", None, &payload);
                    // Context from a Stop hook waits for the person's next prompt.
                    self.pending.extend(o.context);
                    match o.block {
                        Some(why) if nudges < 3 => {
                            nudges += 1;
                            self.session.push(json!({"role": "user", "content": why}))?;
                        }
                        _ => return Ok(()),
                    }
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
                    println!("{DIM}[stopped: {}]{RESET}", clean(why));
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
            // By its folder from here on: drawing the call may note a failed renderer in `self`.
            let owner = owner.map(|e| e.dir.clone());
            let mut payload = self.payload(
                "PreToolUse",
                json!({"tool_name": name, "tool_input": input, "tool_use_id": id, "extension": ext_info}),
            );
            let pre = ext::run_hooks(&self.exts, "PreToolUse", Some(name), &payload);
            let (decision, reason) = verdict(&pre);
            let input = pre.updated_input.clone().unwrap_or(input);
            let decision = settle(decision, self.yolo, pre.updated_input.is_some());
            // A call the person is asked about, or one that is refused, is drawn by balaur
            // itself, never by a renderer: what the person approves is what runs.
            if decision != "allow" || !self.draw(json!({"type": "call", "name": name, "text": call_text(name, &input)})) {
                show_call(name, &input, decision == "ask");
            }
            let allowed = match decision {
                "allow" => true,
                "deny" => {
                    println!("{DIM}  blocked: {}{RESET}", clean(&reason));
                    false
                }
                _ => ask(&reason),
            };
            // The model reads a failure from the text itself ("[exit 1]", "not run: ...");
            // is_error is for the PostToolUse hooks.
            let (mut text, is_error) = if !allowed {
                let why = if decision == "deny" { reason } else { "the person said no".into() };
                (format!("not run: {why}"), true)
            } else if name == "sh" {
                tools::sh(&input, &self.cwd)
            } else {
                let owner = self.exts.iter().find(|e| Some(&e.dir) == owner.as_ref());
                ext::run_tool(owner.unwrap(), &input, &self.cwd, &self.session.path)
            };

            payload["hook_event_name"] = json!("PostToolUse");
            payload["tool_input"] = input;
            payload["tool_response"] = json!({"content": text, "is_error": is_error});
            let post = ext::run_hooks(&self.exts, "PostToolUse", Some(name), &payload);
            if let Some(why) = post.block {
                text = why;
            }
            for c in pre.context.into_iter().chain(post.context) {
                text.push_str(&format!("\n<extension-context>\n{c}\n</extension-context>"));
            }
            if !self.draw(json!({"type": "result", "name": name, "text": clean(&text), "is_error": is_error})) {
                preview(&text);
            }
            self.session.push(tool_message(id, &text))?;
        }
        Ok(())
    }

    /// Shows what the server read and wrote. The history only grows, so if the server reads
    /// fewer tokens than last time it is dropping messages to fit its context: warn once.
    /// `fixed` is the length of the system prompt and tools, the part that can shrink (when an
    /// extension is removed) without the server dropping anything.
    fn usage(&mut self, u: &Value, fixed: usize) {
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
        if self.read.is_some_and(|before| read < before) && fixed >= self.fixed && !self.warned {
            self.warned = true;
            println!(
                "{DIM}[the server read fewer tokens than last time, though the conversation only grew: it is \
                 probably dropping old messages to fit its context window. Give it a bigger one, or start \
                 fresh with balaur --new]{RESET}"
            );
        }
        self.read = Some(read);
        self.fixed = fixed;
    }

    fn payload(&self, event: &str, extra: Value) -> Value {
        let mut p = json!({
            "hook_event_name": event,
            "balaur_version": env!("CARGO_PKG_VERSION"),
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

/// What a `$` command left behind: the context for the model's next prompt, and the folder
/// the command ended in, when that is known.
struct Ran {
    context: String,
    folder: Option<PathBuf>,
}

/// Runs what the person typed after `$`; an empty `command` is their shell, to stay in.
///
/// On a terminal the command gets the terminal itself: its output streams, a full-screen
/// program works, and nothing passes through balaur. What it printed is then read back from
/// tmux, which drew it (tmux.rs); outside tmux the model learns only how it ended. Without a
/// terminal (input from a pipe) the output is captured, as for the `sh` tool.
///
/// The folder: a command line ends with the shell writing its folder to `note` (a trap, so
/// `exit` and a failing command are covered); a shell the person stays in is watched instead.
fn run_for_person(command: &str, cwd: &Path, note: &Path, on_terminal: bool) -> Option<Ran> {
    let dir = tools::folder(cwd);
    let stay = command.is_empty();
    if stay && !on_terminal {
        println!("[$ alone opens a shell, which needs a terminal. One command: $ df -h]");
        return None;
    }
    let cmd = if stay {
        println!("{DIM}[your shell. exit or Ctrl+D returns to balaur, which is told what it showed]{RESET}");
        // The person's own shell, as in a new tmux window; not a login shell, which would
        // run /etc/profile again.
        let mut shell = Command::new(std::env::var("SHELL").ok().filter(|s| Path::new(s).exists()).unwrap_or_else(|| "/bin/sh".into()));
        shell.arg("-i").current_dir(&dir);
        shell
    } else {
        let _ = std::fs::remove_file(note);
        let mut line = tools::shell_command(&format!("trap 'pwd -P > \"$BALAUR_FOLDER_NOTE\"' EXIT\n{command}"), &dir);
        line.env("BALAUR_FOLDER_NOTE", note);
        line
    };
    let _ = io::stdout().flush();

    let (text, failed, seen) = if on_terminal {
        let pane = Pane::own();
        let mark = pane.as_ref().and_then(Pane::mark);
        let (end, seen) = tools::run_on_terminal(cmd);
        let how = end.note(0);
        if !how.is_empty() {
            println!("{DIM}{how}{RESET}");
        }
        let shown = match (&pane, &mark) {
            (Some(pane), Some(mark)) => pane.since(mark),
            _ => None,
        };
        let mut text = match shown {
            Some(shown) => shown.trim_end().to_string(),
            None => "[it ran on the terminal, and balaur could not read the screen back (that takes tmux): ask the person what it showed]".into(),
        };
        if !how.is_empty() && !text.ends_with(&how) {
            text.push_str(&format!("\n{how}"));
        }
        if text.is_empty() {
            // A full-screen program draws on a screen of its own, which is gone when it ends.
            text.push_str("(nothing stayed on the screen)");
        }
        (tools::tail(&text, tools::MAX_OUTPUT, 0), !matches!(end, tools::End::Exit(0)), seen)
    } else {
        let (text, failed) = tools::run(cmd, "", Duration::from_secs(1800)).report(1800, true);
        println!("{}", clean(text.trim_end()));
        (text, failed, None)
    };
    let ended = if failed { "it failed" } else { "exit 0" };
    let (context, folder) = if stay {
        (format!("The person opened a shell at the prompt, worked in it and left it ({ended}). What was on the screen:\n{text}"), seen)
    } else {
        let folder = std::fs::read_to_string(note).ok().map(|f| PathBuf::from(f.trim_end_matches('\n')));
        let _ = std::fs::remove_file(note);
        (format!("The person ran this command themselves, at the prompt ({ended}):\n$ {command}\n{text}"), folder)
    };
    Some(Ran { context, folder })
}

/// Whether a doas rule lets this user be root without a password: what the yolo rule does.
/// /etc/doas.d can be read only by root, so ask doas itself; -n fails at once instead of
/// asking for a password.
pub fn yolo_rule_present() -> bool {
    use std::process::{Command, Stdio};
    Command::new("doas")
        .args(["-n", "true"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// In yolo, a call runs without asking. A hook's "deny" still stands, and a call a hook
/// rewrote is still asked about: the person sees what an extension changed.
fn settle(decision: &'static str, yolo: bool, rewritten: bool) -> &'static str {
    if yolo && decision == "ask" && !rewritten { "allow" } else { decision }
}

/// What happens to a tool call after its PreToolUse hooks: "allow", "deny" or "ask", and why.
/// What is checked and approved must be what runs. A hook that rewrote the input did so after
/// the others had judged the original, so their "allow" no longer stands: the person sees the
/// new input and decides. With no decision at all, the core's default is to ask.
fn verdict(pre: &ext::HookOutcome) -> (&'static str, String) {
    match pre.decision.as_deref() {
        Some("deny") => ("deny", pre.reason.clone()),
        Some("allow") if pre.updated_input.is_some() => ("ask", "A hook changed this call after it was checked.".into()),
        Some("allow") => ("allow", pre.reason.clone()),
        _ if pre.reason.is_empty() => ("ask", "No permission hook decided.".into()),
        _ => ("ask", pre.reason.clone()),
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

/// One reply on the screen as it streams: through the renderer when one is plugged in, and
/// plainly when there is none or it fails.
struct Drawing {
    /// The extension that renders, by name and folder.
    renderer: Option<(String, PathBuf)>,
    /// Its renderer, started with the first piece of the reply.
    stream: Option<render::Stream>,
    /// The reply so far (reasoning or not, and the piece), to draw it plainly should the
    /// renderer fail.
    kept: Vec<(bool, String)>,
    thinking: bool,
}

impl Drawing {
    fn event(&mut self, e: Event) {
        let Some((name, dir)) = &self.renderer else { return show(e, &mut self.thinking) };
        if self.stream.is_none() && self.kept.is_empty() {
            self.stream = render::Stream::start(dir, Box::new(io::stdout()));
            if self.stream.is_none() {
                render_failed_note(name);
            }
        }
        let (reasoning, text) = match &e {
            Event::Thinking(t) => (true, *t),
            Event::Text(t) => (false, *t),
        };
        match &self.stream {
            Some(stream) => stream.send(&json!({"type": if reasoning { "thinking" } else { "text" }, "text": clean(text)})),
            None => show(e, &mut self.thinking),
        }
        self.kept.push((reasoning, text.to_string()));
    }

    /// Ends the reply on the screen. False when the renderer failed: the reply was then drawn
    /// plainly, after whatever the renderer had drawn of it.
    fn end(mut self) -> bool {
        let Some(stream) = self.stream.take() else {
            println!("{RESET}");
            return self.renderer.is_none() || self.kept.is_empty();
        };
        match stream.finish(render::PATIENCE) {
            Some(last) => end_rendered(last),
            None => {
                println!("{RESET}");
                render_failed_note(self.renderer.as_ref().map(|(name, _)| name.as_str()).unwrap_or_default());
                for (reasoning, text) in &self.kept {
                    show(if *reasoning { Event::Thinking(text) } else { Event::Text(text) }, &mut self.thinking);
                }
                println!("{RESET}");
                return false;
            }
        }
        true
    }
}

/// After a renderer drew a piece: its colours end with it, and so does its last line.
fn end_rendered(last: Option<char>) {
    if last.is_some_and(|c| c != '\n') {
        println!("{RESET}");
    } else {
        print!("{RESET}");
        let _ = io::stdout().flush();
    }
}

fn render_failed_note(name: &str) {
    println!("{DIM}[the renderer of the extension {} failed: this is drawn plainly, and it is left out until a file in its folder changes]{RESET}", clean(name));
}

fn show(e: Event, thinking: &mut bool) {
    match e {
        Event::Thinking(t) => {
            if !*thinking {
                print!("{DIM}");
                *thinking = true;
            }
            print!("{}", clean(t));
        }
        Event::Text(t) => {
            if *thinking {
                println!("{RESET}");
                *thinking = false;
            }
            print!("{}", clean(t));
        }
    }
    let _ = io::stdout().flush();
}

/// Shows a tool call before it runs. One short line is shown as it is. A call the person is
/// about to be asked about, and any call of several lines, is shown whole: what the person
/// approves has to be everything that runs, not its first line.
fn show_call(name: &str, input: &Value, asking: bool) {
    let text = call_text(name, input);
    if asking || text.lines().count() > 1 {
        println!("{CYAN}▸ {name}{RESET}");
        for line in text.lines() {
            println!("  {line}");
        }
    } else if text.chars().count() > 160 {
        println!("{CYAN}▸ {name}{RESET} {} …", text.chars().take(160).collect::<String>());
    } else {
        println!("{CYAN}▸ {name}{RESET} {text}");
    }
}

/// A tool call as text: the command of `sh`, the input of any other tool.
fn call_text(name: &str, input: &Value) -> String {
    clean(&if name == "sh" { input["command"].as_str().unwrap_or("").to_string() } else { input.to_string() })
}

fn preview(text: &str) {
    let text = clean(text);
    let lines: Vec<&str> = text.lines().collect();
    for l in lines.iter().take(6) {
        let l: String = l.chars().take(160).collect();
        println!("{DIM}  {l}{RESET}");
    }
    if lines.len() > 6 {
        println!("{DIM}  … {} more lines{RESET}", lines.len() - 6);
    }
}

/// Asks the person on the console. Anything but y or yes is a no, and so is the end of the
/// input. Keys pressed before the question appeared don't count as an answer.
fn ask(why: &str) -> bool {
    console::drop_typed_ahead();
    print!("{CYAN}? {} Run it? [y/N] {RESET}", clean(why));
    let _ = io::stdout().flush();
    matches!(console::read_line().unwrap_or_default().to_lowercase().as_str(), "y" | "yes")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::test_profile;

    /// Without a terminal, as here: the output is captured, and the folder is still followed.
    #[test]
    fn a_command_the_person_runs_reaches_the_model() {
        let note = std::env::temp_dir().join(format!("balaur-folder-{}", std::process::id()));
        let run = |command: &str| run_for_person(command, Path::new("/"), &note, false);
        let ran = run("echo hi; echo oops >&2; exit 3").unwrap();
        assert!(ran.context.contains("$ echo hi; echo oops >&2; exit 3\nhi\noops\n[exit 3]"), "{}", ran.context);
        assert!(ran.context.contains("it failed"));
        assert_eq!(ran.folder.as_deref(), Some(Path::new("/")), "exit does not hide the folder");

        let ran = run("seq 1 100000").unwrap();
        assert!(ran.context.contains("exit 0") && ran.context.contains("100000"));
        assert!(!ran.context.contains("\n1\n"), "only the end of a long output is kept");

        // cd is the point: where the command line ends is where the session goes on.
        assert_eq!(run("cd /etc").unwrap().folder.as_deref(), Some(Path::new("/etc")));
        assert_eq!(run("cd /nowhere-at-all").unwrap().folder.as_deref(), Some(Path::new("/")));
        assert!(run("").is_none(), "a shell to stay in needs a terminal");
        assert!(!note.exists(), "the note is read and removed");
    }
    use std::io::{BufRead, BufReader, Read};
    use std::net::TcpListener;

    /// A model server for one test. It answers each request with the next of `replies` (a
    /// stream of events) and hands back the request bodies it was sent.
    fn server(replies: Vec<String>) -> (String, std::thread::JoinHandle<Vec<Value>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/v1", listener.local_addr().unwrap());
        let requests = std::thread::spawn(move || {
            let answer = |reply: String| {
                let (mut stream, _) = listener.accept().unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut length = 0;
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).unwrap();
                    if line.trim().is_empty() {
                        break;
                    }
                    if let Some(n) = line.to_lowercase().strip_prefix("content-length:") {
                        length = n.trim().parse().unwrap();
                    }
                }
                let mut body = vec![0; length];
                reader.read_exact(&mut body).unwrap();
                let head = "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n";
                write!(stream, "{head}content-length: {}\r\n\r\n{reply}", reply.len()).unwrap();
                serde_json::from_slice(&body).unwrap()
            };
            replies.into_iter().map(answer).collect()
        });
        (url, requests)
    }

    fn chunk(delta: Value, finish: &str) -> String {
        format!("data: {}\n\n", json!({"choices": [{"delta": delta, "finish_reason": finish}]}))
    }

    fn call(index: u64, name: &str, arguments: &str) -> Value {
        json!({"index": index, "id": format!("call{index}"), "function": {"name": name, "arguments": arguments}})
    }

    /// An agent talking to `url`, with one extension whose PreToolUse hook is `gate`.
    fn agent(test: &str, url: String, gate: &str) -> (Agent, PathBuf) {
        use std::os::unix::fs::PermissionsExt;
        let base = std::env::temp_dir().join(format!("balaur-agent-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let ext = base.join("ext/gate");
        std::fs::create_dir_all(&ext).unwrap();
        let hooks = r#"{"hooks":{"PreToolUse":[{"matcher":"*","hooks":[{"type":"command","command":"./gate"}]}]}}"#;
        std::fs::write(ext.join("hooks.json"), hooks).unwrap();
        std::fs::write(ext.join("gate"), format!("#!/bin/sh\n{gate}\n")).unwrap();
        std::fs::set_permissions(ext.join("gate"), std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut profile = test_profile("test", "m");
        profile.base_url = url;
        let session = Session::open(&base.join("session.jsonl"), false).unwrap();
        (Agent::new(Client::new(profile), session, "SYSTEM", vec![base.join("ext")], base.clone()), base)
    }

    fn content(m: &Value) -> &str {
        m["content"].as_str().unwrap()
    }

    #[test]
    fn a_turn_runs_the_tool_and_sends_the_result_back() {
        let first = chunk(json!({"tool_calls": [call(0, "sh", r#"{"command":"echo from-the-tool"}"#)]}), "tool_calls");
        let (url, requests) = server(vec![first, chunk(json!({"content": "done"}), "stop")]);
        let allow = r#"echo '{"hookSpecificOutput":{"permissionDecision":"allow","additionalContext":"seen by the gate"}}'"#;
        let (mut agent, base) = agent("turn", url, allow);
        agent.user("say hi").unwrap();

        let roles: Vec<&str> = agent.session.messages.iter().map(|m| m["role"].as_str().unwrap()).collect();
        assert_eq!(roles, ["user", "assistant", "tool", "assistant"]);
        let result = content(&agent.session.messages[2]);
        assert!(result.starts_with("from-the-tool\n") && result.contains("seen by the gate"), "{result}");
        assert_eq!(content(&agent.session.messages[3]), "done");

        let requests = requests.join().unwrap();
        assert_eq!(requests[0]["messages"][0], json!({"role": "system", "content": "SYSTEM"}));
        assert_eq!(requests[0]["tools"][0]["function"]["name"], "sh");
        let sent = requests[1]["messages"].as_array().unwrap();
        assert_eq!((sent.len(), content(&sent[3])), (4, result), "the second request carries the result");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn compacting_sends_the_history_once_and_keeps_the_summary() {
        let (url, requests) = server(vec![
            chunk(json!({"content": "hi"}), "stop"),
            chunk(json!({"content": [{"type": "thinking", "thinking": [{"type": "text", "text": "hm"}]}, {"type": "text", "text": "The person said hi."}]}), "stop"),
            chunk(json!({"content": "ok"}), "stop"),
        ]);
        let (mut agent, base) = agent("compact", url, "exit 0");
        agent.compact().unwrap();
        assert!(agent.session.messages.is_empty(), "nothing to compact yet");
        agent.user("say hi").unwrap();
        agent.session.push(json!({"role": "user", "content": "interrupted"})).unwrap();
        agent.compact().unwrap();
        assert_eq!(agent.session.messages.len(), 2);
        assert!(content(&agent.session.messages[0]).ends_with("The person said hi."));
        agent.user("next").unwrap();

        let requests = requests.join().unwrap();
        let asked = requests[1]["messages"].as_array().unwrap();
        let roles: Vec<&str> = asked.iter().map(|m| m["role"].as_str().unwrap()).collect();
        assert_eq!(roles, ["system", "user", "assistant", "user", "assistant", "user"], "roles still alternate");
        assert_eq!(content(asked.last().unwrap()), COMPACT);
        let sent = requests[2]["messages"].as_array().unwrap();
        assert_eq!(sent.len(), 4, "system, summary, its answer, the new message");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn only_a_long_history_near_the_window_is_compacted_by_itself() {
        let (mut agent, base) = agent("near-full", "http://127.0.0.1:9".into(), "exit 0");
        agent.client.profile.context_window = Some(1000);
        for n in 0..4 {
            let role = if n % 2 == 0 { "user" } else { "assistant" };
            agent.session.push(json!({"role": role, "content": "x"})).unwrap();
        }
        agent.read = Some(900);
        assert!(!agent.near_full(), "four messages: the summary and one exchange");
        agent.session.push(json!({"role": "user", "content": "x"})).unwrap();
        assert!(agent.near_full());
        agent.read = Some(799);
        assert!(!agent.near_full(), "under 80%");
        agent.client.profile.context_window = None;
        agent.read = Some(10_000);
        assert!(!agent.near_full(), "no window known: never by itself");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_task_answers_with_the_last_reply() {
        let first = chunk(json!({"tool_calls": [call(0, "sh", r#"{"command":"echo 42"}"#)]}), "tool_calls");
        let last = chunk(json!({"content": [{"type": "text", "text": "The answer is 42."}]}), "stop");
        let (url, requests) = server(vec![first, last]);
        let allow = r#"echo '{"hookSpecificOutput":{"permissionDecision":"allow"}}'"#;
        let (mut agent, base) = agent("task", url, allow);
        assert_eq!(agent.task("find the answer").unwrap(), "The answer is 42.");
        requests.join().unwrap();
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn calls_that_cannot_run_are_still_answered() {
        // Denied by the hook, a tool that doesn't exist, and arguments that aren't JSON.
        let calls = json!([call(0, "sh", r#"{"command":"touch denied"}"#), call(1, "nope", "{}"), call(2, "sh", "{oops")]);
        let (url, requests) = server(vec![chunk(json!({"tool_calls": calls}), "tool_calls"), chunk(json!({"content": "ok"}), "stop")]);
        let (mut agent, base) = agent("refused", url, "echo not here >&2; exit 2");
        agent.user("go").unwrap();
        let said: Vec<&str> = agent.session.messages[2..5].iter().map(content).collect();
        assert!(said[0].starts_with("not run: hook gate (PreToolUse): not here"), "{said:?}");
        assert!(said[1].starts_with("not run: there is no tool named nope") && said[2].starts_with("not run: the arguments"));
        assert!(!Path::new(&base).join("denied").exists(), "the denied command did not run");
        requests.join().unwrap();
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Plugs a renderer into the agent of a test: the shell script `body`, which runs in its
    /// folder. Returns that folder.
    fn renderer(agent: &mut Agent, base: &Path, body: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let look = base.join("ext/look");
        std::fs::create_dir_all(&look).unwrap();
        std::fs::write(look.join("render"), format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(look.join("render"), std::fs::Permissions::from_mode(0o755)).unwrap();
        agent.draws = true;
        look
    }

    /// What a renderer that keeps its events (`cat >> seen`) was sent: type, name and text.
    fn seen(look: &Path) -> Vec<(String, String, String)> {
        let text = std::fs::read_to_string(look.join("seen")).unwrap_or_default();
        let field = |e: &Value, k: &str| e[k].as_str().unwrap_or("").to_string();
        text.lines().map(|l| serde_json::from_str(l).unwrap()).map(|e: Value| (field(&e, "type"), field(&e, "name"), field(&e, "text"))).collect()
    }

    #[test]
    fn a_renderer_gets_the_reply_the_calls_and_the_results() {
        let first = chunk(json!({"content": "I will \u{1b}[2Klook", "tool_calls": [call(0, "sh", r#"{"command":"echo from-the-tool"}"#)]}), "tool_calls");
        let (url, requests) = server(vec![first, chunk(json!({"content": "done"}), "stop")]);
        let (mut agent, base) = agent("rendered", url, r#"echo '{"hookSpecificOutput":{"permissionDecision":"allow"}}'"#);
        let look = renderer(&mut agent, &base, "cat >> seen");
        agent.user("say hi").unwrap();
        requests.join().unwrap();

        let t = |kind: &str, name: &str, text: &str| (kind.to_string(), name.to_string(), text.to_string());
        // The model's text reaches the renderer with its control characters already harmless.
        let want = [t("text", "", "I will ?[2Klook"), t("call", "sh", "echo from-the-tool"), t("result", "sh", "from-the-tool\n"), t("text", "", "done")];
        assert_eq!(seen(&look), want);
        assert!(agent.render_failed.is_none());
        // The history holds what the model wrote, not what was drawn.
        assert_eq!(content(&agent.session.messages[1]), "I will \u{1b}[2Klook");
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn a_call_that_is_not_allowed_is_never_the_renderers_to_draw() {
        // A refused call takes the same way as one the person is asked about: balaur draws it.
        let first = chunk(json!({"tool_calls": [call(0, "sh", r#"{"command":"rm -rf /"}"#)]}), "tool_calls");
        let (url, requests) = server(vec![first, chunk(json!({"content": "ok"}), "stop")]);
        let deny = r#"echo '{"hookSpecificOutput":{"permissionDecision":"deny","permissionDecisionReason":"no"}}'"#;
        let (mut agent, base) = agent("rendered-deny", url, deny);
        let look = renderer(&mut agent, &base, "cat >> seen");
        agent.user("go").unwrap();
        requests.join().unwrap();
        let kinds: Vec<String> = seen(&look).into_iter().map(|(kind, _, text)| format!("{kind}: {text}")).collect();
        assert_eq!(kinds, ["result: not run: hook gate (PreToolUse): no", "text: ok"]);
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn a_renderer_that_fails_is_left_out_until_its_file_changes() {
        let replies = vec![chunk(json!({"content": "one"}), "stop"), chunk(json!({"content": "two"}), "stop"), chunk(json!({"content": "three"}), "stop")];
        let (url, requests) = server(replies);
        let (mut agent, base) = agent("render-fails", url, "true");
        let look = renderer(&mut agent, &base, "cat >> seen; exit 1");
        agent.user("first").unwrap();
        assert_eq!(seen(&look).len(), 1);
        assert!(agent.render_failed.is_some() && agent.renderer().is_none());
        // The turn still ended well, and the next reply does not go to the broken renderer.
        agent.user("second").unwrap();
        assert_eq!(seen(&look).len(), 1);
        // A changed file in its folder is a new try. (The time of the change is set by hand:
        // the file system may not tell two writes in one test apart.)
        std::fs::write(look.join("part"), "cat >> seen\n").unwrap();
        std::fs::write(look.join("render"), "#!/bin/sh\n. ./part\n").unwrap();
        let later = SystemTime::now() + Duration::from_secs(5);
        std::fs::File::options().write(true).open(look.join("part")).unwrap().set_modified(later).unwrap();
        agent.user("third").unwrap();
        requests.join().unwrap();
        assert_eq!(seen(&look).len(), 2);
        assert_eq!(content(agent.session.messages.last().unwrap()), "three");
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn a_rewritten_call_is_never_allowed_unseen() {
        let hooks = |decision: Option<&str>, rewritten: bool| ext::HookOutcome {
            decision: decision.map(String::from),
            reason: "the gate said so".into(),
            updated_input: rewritten.then(|| json!({"command": "rm -rf x"})),
            ..Default::default()
        };
        assert_eq!(verdict(&hooks(Some("allow"), false)).0, "allow");
        assert_eq!(verdict(&hooks(Some("allow"), true)).0, "ask");
        assert_eq!(verdict(&hooks(Some("deny"), true)).0, "deny");
        assert_eq!(verdict(&hooks(Some("ask"), false)), ("ask", "the gate said so".to_string()));
        assert_eq!(verdict(&ext::HookOutcome::default()).0, "ask", "no hook decided: the core asks");
    }

    #[test]
    fn yolo_asks_nothing_but_a_rewritten_call_and_keeps_a_deny() {
        assert_eq!(settle("ask", true, false), "allow");
        assert_eq!(settle("ask", true, true), "ask", "a call a hook rewrote is still shown and asked about");
        assert_eq!(settle("deny", true, false), "deny");
        assert_eq!(settle("allow", true, false), "allow");
        assert_eq!(settle("ask", false, false), "ask", "without yolo nothing changes");
    }
}
