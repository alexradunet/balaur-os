//! The agent loop: send the conversation, show the reply as it streams, run the tools it asks
//! for (through the hooks), send the results back, and repeat until the model is done.

use crate::chat::{self, Client, Event};
use crate::console::{self, clean};
use crate::ext::{self, Ext};
use crate::provider;
use crate::render;
use crate::session::{self, tool_calls, tool_message, Session, SUMMARY_HEAD};
use crate::tmux::Pane;
use crate::tools;
use serde_json::{json, Value};
use std::io::{self, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

const BOLD: &str = "\x1b[1m";
const DIM: &str = "\x1b[2m";
const CYAN: &str = "\x1b[36m";
const RESET: &str = "\x1b[0m";

/// Logged before a prompt that would otherwise follow a tool result or another prompt (what an
/// interrupted turn leaves behind): some servers accept a prompt only after the model's turn.
const INTERRUPTED: &str = "(no reply: the turn was interrupted)";

/// What opens each piece of context added to a prompt after what the person typed: from
/// hooks, a `$` command, a yolo note. It is the model's to read, and is not shown again.
const CONTEXT: &str = "\n\n<extension-context>\n";

/// What opens a message the person typed while the model was working: steering, sent after the
/// tool results that were already logged. The marker itself is not shown again (typed).
const STEER: &str = "(the person typed this while you were working)\n";

/// What the model is asked when the history is compacted.
const COMPACT: &str = "Write a summary of this conversation so far, for yourself: it will replace the \
    history, and you will continue from it with nothing else. Keep the person's goals and \
    preferences; decisions and why; exact paths, commands and names that matter; what was done \
    and checked; what is open, and the next step. Plain text, at most 600 words. Do not call tools.";

/// The doas rule that gives root without a password while yolo is on. A drop-in, read after
/// Alpine's own rules in /etc/doas.d, so it wins; it exists only while yolo is on.
pub const YOLO_RULE: &str = "/etc/doas.d/balaur-yolo.conf";

/// What the model is told when yolo is on: with the person's next message after /yolo, and
/// at the start of a conversation begun in yolo (/new).
const YOLO_ON: &str = "The person switched yolo on: every tool call runs without asking, and doas needs no password. Do the task without asking first, root included, and say what you did. Never add or remove the yolo rule yourself: only the person switches yolo.";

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
    /// The prompt tokens the server reported for the previous request.
    read: Option<u64>,
    /// What was already said about broken extensions: they are rescanned before every request,
    /// and each problem is worth saying once.
    noted: Vec<String>,
    /// Yolo, switched on by the person with /yolo: no tool call is asked about.
    pub yolo: bool,
    /// Whether the yolo rule is in place. A field, so that a test can answer.
    pub yolo_rule: Box<dyn Fn() -> bool>,
    /// Whether an extension's renderer may draw: only when the output is a terminal.
    draws: bool,
    /// The folder of the renderer that failed last: it is left out until that folder is taken
    /// out of the scanned ones (the way to change an extension), so a broken one is said once.
    render_failed: Option<PathBuf>,
    /// Asks the person whether a call may run, with the reason: the question on the console.
    /// A field, so that a test can answer.
    pub ask: Box<dyn FnMut(&str) -> bool>,
    /// What the person typed while the model was working, to steer it with after the tools
    /// running now: the console's typed-ahead queue. A field, so that a test can say.
    pub steering: Box<dyn FnMut() -> Vec<String>>,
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
            noted: Vec::new(),
            yolo: false,
            yolo_rule: Box::new(yolo_rule_present),
            draws: io::stdout().is_terminal(),
            render_failed: None,
            ask: Box::new(ask),
            steering: Box::new(console::take_steering),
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
        // A renderer that failed gets a new try once its folder has been out of the scan.
        if self.render_failed.as_ref().is_some_and(|dir| !self.exts.iter().any(|e| e.dir == *dir)) {
            self.render_failed = None;
        }
    }

    /// The extension whose renderer draws now, by name and folder, if one does.
    fn renderer(&self) -> Option<(String, PathBuf)> {
        let ext = render::pick(&self.exts).filter(|_| self.draws)?;
        (self.render_failed.as_ref() != Some(&ext.dir)).then(|| (ext.name.clone(), ext.dir.clone()))
    }

    /// Draws whole pieces through one run of the renderer: a tool call, a result, or a
    /// conversation shown again. False when there is none or it failed: the caller then draws
    /// them plainly.
    fn draw(&mut self, events: &[Value]) -> bool {
        let Some((name, dir)) = self.renderer() else { return false };
        let drawn = render::Stream::start(&dir, Box::new(io::stdout())).and_then(|stream| {
            events.iter().for_each(|e| stream.send(e));
            stream.finish(render::PATIENCE)
        });
        match drawn {
            Some(last) => end_rendered(last),
            None => {
                println!("{RESET}");
                render_failed_note(&name);
                self.render_failed = Some(dir);
            }
        }
        drawn.is_some()
    }

    /// Sends one request and draws the reply as it streams.
    fn request(&mut self, system: &str, tools: &[Value], history: &[Value]) -> Result<chat::Reply, chat::Error> {
        let renderer = self.renderer();
        let mut drawing = Drawing { renderer: renderer.clone(), stream: None, started: false, thinking: false };
        let reply = self.client.send(system, tools, history, &mut |e| drawing.event(e));
        let drawn = drawing.end();
        if drawn != Drawn::Well {
            self.render_failed = renderer.map(|(_, dir)| dir);
        }
        // The reply itself is whole: it is drawn plainly, below what the renderer drew of it.
        if let (Drawn::CutShort, Ok(reply)) = (drawn, &reply) {
            println!("{}", clean(&chat::text(&reply.message)));
        }
        reply
    }

    /// Switches yolo on or off for the person, who typed /yolo or /yolo off. On, a doas rule
    /// gives root without a password: doas asks for the password once, to add it. Off, the rule
    /// is removed. Each change is committed in /etc, and the model is told with the next prompt.
    pub fn set_yolo(&mut self, on: bool) {
        // Off, with no rule left to remove: there is nothing to ask a password for.
        if !on && !self.yolo_holds() && !(self.yolo_rule)() {
            println!("{DIM}[yolo off]{RESET}");
            return;
        }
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
            YOLO_ON.into()
        } else {
            "The person switched yolo off: doas asks for the password again, and the usual questions are back. Ask before the changes your instructions name.".into()
        });
        println!("{DIM}[yolo {}]{RESET}", if on { "on" } else { "off" });
    }

    /// Yolo lasts as long as its rule. The rule can go without balaur: the head balaur keeps
    /// running when the person leaves, and the `head` extension removes the rule then. Yolo
    /// ends here too, and the questions are back. Says whether yolo is on.
    pub fn yolo_holds(&mut self) -> bool {
        if self.yolo && !(self.yolo_rule)() {
            self.yolo = false;
            println!("{DIM}[yolo off: its rule is gone, as when you leave. /yolo switches it on again]{RESET}");
            self.pending.push("Yolo is off: its doas rule was removed, which happens when the person leaves. doas asks for the password again, and the usual questions are back. Ask before the changes your instructions name.".into());
        }
        self.yolo
    }

    /// Starts a fresh conversation for the person, who typed /new, as `--new` does when
    /// balaur starts: the log so far is moved aside and kept, and the SessionStart hooks run
    /// as for a new session. What was waiting to go with the next message of the old
    /// conversation is dropped; that yolo is on is said again.
    pub fn fresh(&mut self) -> Result<(), String> {
        let kept = self.session.fresh()?;
        self.changed();
        self.start();
        match kept {
            Some(file) => println!("{DIM}[a new conversation; the one before it is kept in {}]{RESET}", clean(&file.display().to_string())),
            None => println!("{DIM}[a new conversation]{RESET}"),
        }
        Ok(())
    }

    /// The session holds another conversation now (/new, /resume). What was waiting to go
    /// with the next message of the one before is dropped, and so is how full its context
    /// was; that yolo is on is said again, to a model that may not have been told.
    fn changed(&mut self) {
        self.read = None;
        self.pending.clear();
        if self.yolo_holds() {
            self.pending.push(YOLO_ON.into());
        }
        self.rescan();
    }

    /// For the person, who typed /resume: lists the conversations set aside, the one left last
    /// first. With a number from that list (`which`), goes back to that conversation: the one
    /// so far is set aside and kept, the chosen one is shown again, and the SessionStart hooks
    /// run as for a session that is resumed.
    pub fn resume(&mut self, which: &str) -> Result<(), String> {
        let kept = session::kept(&self.session.path);
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        if which.is_empty() {
            if kept.is_empty() {
                println!("{DIM}[no other conversation is kept. /new sets this one aside and starts another]{RESET}");
                return Ok(());
            }
            for (i, k) in kept.iter().take(LISTED).enumerate() {
                let (first, count) = k.summary();
                let first = clean(typed(&first)).split_whitespace().collect::<Vec<_>>().join(" ");
                let began: String = first.chars().take(60).collect();
                let cut = if first.chars().count() > 60 { " ..." } else { "" };
                println!("{:>3}  {:>10}  {count:>4} messages  {began}{cut}", i + 1, age(now.saturating_sub(k.stamp)));
            }
            if kept.len() > LISTED {
                println!("{DIM}[and {} older ones, beside {}]{RESET}", kept.len() - LISTED, clean(&self.session.path.display().to_string()));
            }
            println!("{DIM}[/resume 1 goes back to the first; the conversation you are in is set aside and kept]{RESET}");
            return Ok(());
        }
        let chosen = which.parse::<usize>().ok().and_then(|n| kept.get(n.checked_sub(1)?));
        let chosen = chosen.ok_or_else(|| format!("there is no conversation {which}; /resume lists them"))?;
        let left = self.session.resume(&chosen.path)?;
        self.changed();
        let back = format!("back in the conversation left {}", age(now.saturating_sub(chosen.stamp)));
        match left {
            Some(file) => println!("{DIM}[{back}; the one you were in is kept in {}]{RESET}", clean(&file.display().to_string())),
            None => println!("{DIM}[{back}]{RESET}"),
        }
        self.enter();
        Ok(())
    }

    /// For the person, who typed /model: lists what the model can be changed to, or changes
    /// it to `which`, a number from that list or a name. The list is the saved provider
    /// profiles (each a server and a model), then the models the server in use lists itself.
    /// The change lasts until balaur is quit: at the start, the provider files decide.
    /// Nothing is sent to try the new model: the next message shows whether it answers, and
    /// the conversation goes on with it (chat::prepare gives each server only what is its own).
    pub fn model(&mut self, which: &str, config: &str, env: provider::Env) -> Result<(), String> {
        let saved = provider::profiles(config);
        let current = self.client.profile.name.clone();
        let mark = |in_use: bool| if in_use { '*' } else { ' ' };
        if which.is_empty() {
            let width = saved.iter().map(|(name, _)| name.chars().count()).max().unwrap_or(0);
            println!("{DIM}[saved providers]{RESET}");
            for (i, (name, p)) in saved.iter().enumerate() {
                let model = clean(p["model"].as_str().unwrap_or("?"));
                println!("{:>3} {} {:width$}  {model}", i + 1, mark(*name == current), clean(name));
            }
            let served = self.client.models().unwrap_or_default();
            if served.is_empty() {
                println!("{DIM}[{} lists no models of its own]{RESET}", clean(&current));
            } else {
                println!("{DIM}[models that {} lists]{RESET}", clean(&current));
                for (i, id) in served.iter().take(SERVED).enumerate() {
                    println!("{:>3} {} {}", saved.len() + i + 1, mark(*id == self.client.profile.model), clean(id));
                }
                if served.len() > SERVED {
                    println!("{DIM}[and {} more: /model NAME takes any of them]{RESET}", served.len() - SERVED);
                }
            }
            let p = &self.client.profile;
            println!("{DIM}[in use: {} via {}. /model N or /model NAME changes it, until balaur is quit]{RESET}", clean(&p.model), clean(&p.name));
            return Ok(());
        }
        // A saved provider, by its number or its name: no server is asked.
        let number = which.parse::<usize>().ok();
        let numbered = number.and_then(|n| n.checked_sub(1)).filter(|i| *i < saved.len());
        if let Some(i) = numbered.or_else(|| saved.iter().position(|(name, _)| name == which)) {
            return self.use_profile(&saved[i].0, config, env);
        }
        let served = self.client.models().unwrap_or_default();
        let numbered = number.and_then(|n| n.checked_sub(saved.len() + 1)).filter(|i| *i < SERVED).and_then(|i| served.get(i));
        let Some(id) = numbered.or_else(|| served.iter().find(|id| *id == which)).cloned() else {
            let lists = if served.is_empty() { " (the server in use lists no models: another model of it needs a provider file)" } else { "" };
            return Err(format!("there is no provider or model {which}; /model lists them{lists}"));
        };
        // The model the provider's file names comes with the file's other settings.
        if saved.iter().any(|(name, p)| *name == current && p["model"] == id.as_str()) {
            return self.use_profile(&current, config, env);
        }
        let p = &mut self.client.profile;
        p.model = id;
        p.context_window = None;
        println!("{DIM}[the model is now {} via {}, until balaur is quit. Its context window is not known,", clean(&p.model), clean(&p.name));
        println!(" so nothing is compacted by itself: /compact does it]{RESET}");
        self.model_changed();
        Ok(())
    }

    /// Tells the ModelChange hooks that another model answers from now on: what shows the
    /// model (a status row) is right before the next message, not after it.
    fn model_changed(&mut self) {
        let payload = self.payload("ModelChange", json!({}));
        let o = ext::run_hooks(&self.exts, "ModelChange", None, &payload);
        self.pending.extend(o.context);
    }

    /// Changes to the saved provider `name`, as its file describes it. BALAUR_MODEL and
    /// BALAUR_BASE_URL do not reach it: they were for the provider balaur started with. A
    /// file that cannot be used is an error, and the model stays what it was.
    fn use_profile(&mut self, name: &str, config: &str, env: provider::Env) -> Result<(), String> {
        let file_only = |k: &str| if matches!(k, "BALAUR_MODEL" | "BALAUR_BASE_URL") { None } else { env(k) };
        let profile = provider::profile(name, config, &file_only)?;
        if let Some(key) = &profile.key_env {
            tools::hide_env(key);
        }
        // A new client: how long a server may stay silent is built into it.
        let attempts = self.client.attempts;
        self.client = Client::new(profile);
        self.client.attempts = attempts;
        let p = &self.client.profile;
        println!("{DIM}[the model is now {} via {}, until balaur is quit]{RESET}", clean(&p.model), clean(&p.name));
        self.model_changed();
        Ok(())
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
        // An empty reply, or one that was cut off or turned into a tool call, is no summary:
        // the history it would replace is worth more.
        if reply.finish != "stop" || summary.is_empty() || summary == chat::EMPTY {
            return Err("the model gave no whole summary; nothing was changed".into());
        }
        let before = self.session.messages.len();
        self.session.compact(&summary)?;
        self.read = None;
        println!("{DIM}[compacted {before} messages into one summary; the whole log stays in {}]{RESET}", self.session.path.display());
        Ok(())
    }

    /// Runs one task as a sub-agent (`--task`): the task is the person's message, and the
    /// text of the last reply is the answer. A turn that ended any other way than the model
    /// finishing is an error: the parent must not take half an answer for a whole one.
    pub fn task(&mut self, text: &str) -> Result<String, String> {
        let ended = self.user(text)?;
        if ended != "stop" {
            return Err(format!("the task did not finish ({ended})"));
        }
        let last = self.session.messages.iter().rev().find(|m| m["role"] == "assistant");
        Ok(last.map(chat::text).unwrap_or_default().trim().to_string())
    }

    /// Runs what the person typed after `$`, on the terminal itself, and tells the model with
    /// the next prompt what it left on the screen. `$` alone is a shell, until the person
    /// leaves it. No hook is asked: the person typed it. Each one starts in the session's
    /// working folder, like the model's `sh` calls: a `cd` ends with its command.
    pub fn shell(&mut self, command: &str) {
        let on_terminal = io::stdin().is_terminal() && io::stdout().is_terminal();
        self.pending.extend(run_for_person(command, &self.cwd, on_terminal));
    }

    /// Shows the session's conversation again, as it was read: what the person typed, what the
    /// model answered, each tool call and its result. A compacted conversation is shown from
    /// its summary on. The renderer draws all of it in one run; without one, or when it fails,
    /// balaur draws it plainly.
    pub fn replay(&mut self) {
        let messages = &self.session.messages;
        let compacted = messages.first().is_some_and(|m| chat::text(m).starts_with(SUMMARY_HEAD));
        if compacted {
            let log = clean(&self.session.path.display().to_string());
            println!("{DIM}[earlier messages were compacted into a summary; the whole log is in {log}]{RESET}");
        }
        // The summary and the short answer to it stand for the history: they are not shown.
        let events = pieces(&messages[if compacted { 2.min(messages.len()) } else { 0 }..]);
        if !events.is_empty() && !self.draw(&events) {
            events.iter().for_each(plain);
        }
    }

    /// Comes into the session's conversation, when balaur starts and after /resume: shows it
    /// again, runs the SessionStart hooks, and says when its last turn was interrupted.
    pub fn enter(&mut self) {
        self.replay();
        if self.start() {
            println!("[the last turn was interrupted before the model answered; your next message continues from there]");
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

    /// Sends what the person typed and runs the turn. Says how the turn ended: "stop" when
    /// the model finished, "not_sent" when a hook kept the prompt back, or the reason the
    /// reply stopped early ("length", ...).
    pub fn user(&mut self, text: &str) -> Result<String, String> {
        self.rescan();
        let payload = self.payload("UserPromptSubmit", json!({"prompt": text}));
        let o = ext::run_hooks(&self.exts, "UserPromptSubmit", None, &payload);
        if let Some(why) = o.block {
            println!("{DIM}[not sent: {}]{RESET}", clean(&why));
            self.turn_ended("not_sent");
            return Ok("not_sent".into());
        }
        let ended = self.prompt(text, o.context);
        if ended.is_err() {
            self.turn_ended("error");
        }
        ended
    }

    fn prompt(&mut self, text: &str, context: Vec<String>) -> Result<String, String> {
        if self.near_full() {
            println!("{DIM}[the context window is 80% full: compacting before this message]{RESET}");
            if let Err(e) = self.compact() {
                println!("{DIM}[not compacted: {}]{RESET}", clean(&e));
            }
        }
        let mut content = text.to_string();
        for c in self.pending.drain(..).chain(context) {
            content.push_str(&format!("{CONTEXT}{c}\n</extension-context>"));
        }
        if self.session.messages.last().is_some_and(|m| m["role"] != "assistant") {
            self.session.push(json!({"role": "assistant", "content": INTERRUPTED}))?;
        }
        self.session.push(json!({"role": "user", "content": content}))?;
        self.run_turn()
    }

    /// Tells the Stop hooks of a turn that ended without the model finishing (`reason`: an
    /// error, a prompt that was not sent, a reply that stopped early), so that what a hook
    /// switched on when the turn began is switched off. Nothing can keep such a turn going:
    /// a block is not looked at.
    fn turn_ended(&mut self, reason: &str) {
        let payload = self.payload("Stop", json!({"stop_hook_active": false, "reason": reason}));
        let o = ext::run_hooks(&self.exts, "Stop", None, &payload);
        self.pending.extend(o.context);
    }

    pub fn run_turn(&mut self) -> Result<String, String> {
        let (mut nudges, mut cutoffs) = (0, 0);
        loop {
            // The prompt and tools are rebuilt from the extensions before every request, so a
            // new or changed extension is live on the next one. They come out byte for byte the
            // same while nothing changes, which keeps a server's prompt cache useful.
            self.rescan();
            let system = system_prompt(self.base, &self.exts);
            let mut tools = vec![tools::sh_definition()];
            tools.extend(self.exts.iter().filter_map(|e| e.tool.clone()));
            let history = chat::prepare(&self.session.messages, &self.session.origins, &self.client.profile);
            let reply = self.request(&system, &tools, &history)?;
            if let Some(u) = &reply.usage {
                self.usage(u);
            }
            let calls: Vec<Value> = tool_calls(&reply.message).cloned().collect();
            self.session.push_reply(reply.message, self.client.profile.origin())?;

            match reply.finish.as_str() {
                "tool_calls" => self.run_tools(&calls)?,
                "stop" => {
                    // The model is done: a Stop hook may send it back to work, with its reason.
                    let payload = self.payload("Stop", json!({"stop_hook_active": nudges > 0, "reason": "stop"}));
                    let o = ext::run_hooks(&self.exts, "Stop", None, &payload);
                    // Context from a Stop hook waits for the person's next prompt.
                    self.pending.extend(o.context);
                    match o.block {
                        Some(why) if nudges < 3 => {
                            nudges += 1;
                            self.session.push(json!({"role": "user", "content": why}))?;
                        }
                        _ => return Ok("stop".into()),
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
                    self.turn_ended(why);
                    return Ok(why.to_string());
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
            // Only a call that would be asked about looks for the rule: one doas, no more.
            let yolo = decision == "ask" && self.yolo_holds();
            let decision = settle(decision, yolo, pre.updated_input.is_some());
            // A call the person is asked about, or one that is refused, is drawn by balaur
            // itself, never by a renderer: what the person approves is what runs.
            let shown = call_text(name, &input);
            if decision != "allow" || !self.draw(&[json!({"type": "call", "name": name, "text": shown})]) {
                show_call(name, &shown, decision == "ask");
            }
            let allowed = match decision {
                "allow" => true,
                "deny" => {
                    println!("{DIM}  blocked: {}{RESET}", clean(&reason));
                    false
                }
                _ => {
                    self.notify("permission_prompt", &reason);
                    let yes = (self.ask)(&reason);
                    self.notify("permission_answered", &reason);
                    yes
                }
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
            if !self.draw(&[json!({"type": "result", "name": name, "text": clean(&text), "is_error": is_error})]) {
                preview(&text);
            }
            self.session.push(tool_message(id, &text))?;
        }
        // What the person typed while the tools ran goes to the model now, after the results.
        let lines = (self.steering)();
        self.steer_lines(lines)?;
        Ok(())
    }

    /// Sends the lines the person typed while the model was working to the model now, after the
    /// tool results that are already in the log, each drawn like a message of theirs.
    fn steer_lines(&mut self, lines: Vec<String>) -> Result<(), String> {
        for line in lines {
            if line.trim().is_empty() {
                continue;
            }
            let event = json!({"type": "user", "text": clean(&line)});
            if !self.draw(std::slice::from_ref(&event)) {
                plain(&event);
            }
            self.session.push(json!({"role": "user", "content": format!("{STEER}{line}")}))?;
        }
        Ok(())
    }

    /// Tells the extensions that the person is being asked about a call, and then that they
    /// have answered, so that one can show it (a mark in a status row, say). Nothing these
    /// hooks print or return is read: the answer is the person's alone.
    fn notify(&mut self, kind: &str, message: &str) {
        let payload = self.payload("Notification", json!({"notification_type": kind, "message": message}));
        ext::run_hooks(&self.exts, "Notification", None, &payload);
    }

    /// Shows what the server read and wrote, and keeps the first for `near_full`.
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
        self.read = Some(read);
    }

    /// What every hook is told, and `extra` for its event. `context_tokens` is what the
    /// server read for the last request, so how full the context is; null until a reply said
    /// it, and again after /new, /resume and a compaction. `context_window` is null when the
    /// provider's file does not give one.
    fn payload(&self, event: &str, extra: Value) -> Value {
        let profile = &self.client.profile;
        let mut p = json!({
            "hook_event_name": event,
            "balaur_version": env!("CARGO_PKG_VERSION"),
            "session_id": self.session.path,
            "transcript_path": self.session.path,
            "cwd": self.cwd,
            "model": profile.model,
            "provider": profile.name,
            "context_tokens": self.read,
            "context_window": profile.context_window,
        });
        if let (Some(p), Some(e)) = (p.as_object_mut(), extra.as_object()) {
            p.extend(e.clone());
        }
        p
    }
}

/// Runs what the person typed after `$`; an empty `command` is their shell, to stay in.
/// Returns the context for the model's next prompt: what ran, and what it showed.
///
/// On a terminal the command gets the terminal itself: its output streams, a full-screen
/// program works, and nothing passes through balaur. What it printed is then read back from
/// tmux, which drew it (tmux.rs); outside tmux the model learns only how it ended. Without a
/// terminal (input from a pipe) the output is captured, as for the `sh` tool.
fn run_for_person(command: &str, cwd: &Path, on_terminal: bool) -> Option<String> {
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
        tools::shell_command(command, &dir)
    };
    let _ = io::stdout().flush();

    let (text, failed) = if on_terminal {
        let pane = Pane::own();
        let mark = pane.as_ref().and_then(Pane::mark);
        let end = tools::run_on_terminal(cmd);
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
        (tools::tail(&text, tools::MAX_OUTPUT, 0), !matches!(end, tools::End::Exit(0)))
    } else {
        let (text, failed) = tools::run(cmd, "", Duration::from_secs(1800)).report(1800, true);
        println!("{}", clean(text.trim_end()));
        (text, failed)
    };
    let ended = if failed { "it failed" } else { "exit 0" };
    Some(if stay {
        format!("The person opened a shell at the prompt, worked in it and left it ({ended}). What was on the screen:\n{text}")
    } else {
        format!("The person ran this command themselves, at the prompt ({ended}):\n$ {command}\n{text}")
    })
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
/// plainly when there is none or it cannot start.
struct Drawing {
    /// The extension that renders, by name and folder.
    renderer: Option<(String, PathBuf)>,
    /// Its renderer, started with the first piece of the reply.
    stream: Option<render::Stream>,
    started: bool,
    thinking: bool,
}

/// How the drawing of a reply ended.
#[derive(PartialEq)]
enum Drawn {
    Well,
    /// The renderer could not start: the reply was drawn plainly as it streamed.
    Plainly,
    /// The renderer failed on the way: what it drew of the reply may stop anywhere.
    CutShort,
}

impl Drawing {
    fn event(&mut self, e: Event) {
        let Some((name, dir)) = &self.renderer else { return show(e, &mut self.thinking) };
        if !self.started {
            self.started = true;
            self.stream = render::Stream::start(dir, Box::new(io::stdout()));
            if self.stream.is_none() {
                render_failed_note(name);
            }
        }
        let Some(stream) = &self.stream else { return show(e, &mut self.thinking) };
        let (kind, text) = match e {
            Event::Thinking(t) => ("thinking", t),
            Event::Text(t) => ("text", t),
        };
        stream.send(&json!({"type": kind, "text": clean(text)}));
    }

    /// Ends the reply on the screen.
    fn end(mut self) -> Drawn {
        let Some(stream) = self.stream.take() else {
            println!("{RESET}");
            return if self.started && self.renderer.is_some() { Drawn::Plainly } else { Drawn::Well };
        };
        match stream.finish(render::PATIENCE) {
            Some(last) => {
                end_rendered(last);
                Drawn::Well
            }
            None => {
                println!("{RESET}");
                render_failed_note(self.renderer.as_ref().map(|(name, _)| name.as_str()).unwrap_or_default());
                Drawn::CutShort
            }
        }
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
    println!("{DIM}[the renderer of the extension {} failed: this is drawn plainly, and it is left out until its folder is taken out and plugged in again]{RESET}", clean(name));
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
fn show_call(name: &str, text: &str, asking: bool) {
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

/// A conversation as the events that show it again, each a whole piece. What the person typed
/// is a `user` event, without the context that was added to it for the model. A reply is its
/// text, without the reasoning. A tool's result follows its call, which is found by its id in
/// the reply before it: here every call is shown, also one the person was asked about, since
/// nothing runs and nothing is asked. The log does not say whether a result was an error.
fn pieces(messages: &[Value]) -> Vec<Value> {
    let mut events = Vec::new();
    let mut calls: Vec<&Value> = Vec::new();
    for m in messages {
        match m["role"].as_str() {
            Some("user") => events.push(json!({"type": "user", "text": clean(typed(&chat::text(m)))})),
            Some("assistant") => {
                let text = clean(chat::text(m).trim_end());
                if !text.is_empty() {
                    events.push(json!({"type": "text", "text": text + "\n"}));
                }
                calls = tool_calls(m).collect();
            }
            Some("tool") => {
                let call = calls.iter().find(|c| c["id"] == m["tool_call_id"]).map(|c| &c["function"]);
                let name = call.and_then(|f| f["name"].as_str()).unwrap_or("");
                if let Some(raw) = call.map(|f| f["arguments"].as_str().unwrap_or("")) {
                    let text = match serde_json::from_str::<Value>(raw) {
                        Ok(input) if input.is_object() => call_text(name, &input),
                        _ => clean(raw),
                    };
                    events.push(json!({"type": "call", "name": name, "text": text}));
                }
                events.push(json!({"type": "result", "name": name, "text": clean(&chat::text(m)), "is_error": false}));
            }
            _ => {}
        }
    }
    events
}

/// How many of the models a server lists /model shows and numbers.
const SERVED: usize = 40;

/// How many conversations /resume lists.
const LISTED: usize = 20;

/// How long ago, in words short enough for a list: "40 s ago", "5 min ago", "3 h ago", "12 d ago".
fn age(seconds: u64) -> String {
    match seconds {
        0..60 => format!("{seconds} s ago"),
        60..3600 => format!("{} min ago", seconds / 60),
        3600..86_400 => format!("{} h ago", seconds / 3600),
        _ => format!("{} d ago", seconds / 86_400),
    }
}

/// What the person typed, from a prompt or a steering message as it is logged: the steering marker
/// before it, and the context after it, are left out.
fn typed(content: &str) -> &str {
    let content = content.strip_prefix(STEER).unwrap_or(content);
    content.find(CONTEXT).map_or(content, |end| &content[..end])
}

/// Draws one event of a conversation shown again, without a renderer. What the person typed
/// is bold and starts with the mark of the prompt it was typed at.
fn plain(event: &Value) {
    let field = |k: &str| event[k].as_str().unwrap_or("");
    match field("type") {
        "user" => {
            println!();
            for (i, line) in field("text").lines().enumerate() {
                println!("{BOLD}{}{line}{RESET}", if i == 0 { "› " } else { "  " });
            }
        }
        "call" => show_call(field("name"), field("text"), false),
        "result" => preview(field("text")),
        _ => println!("{}", field("text").trim_end()),
    }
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
/// input. Keys pressed before the question appeared don't count as an answer: they were parked,
/// and become steering for the model after the tools, or wait for the prompt.
fn ask(why: &str) -> bool {
    console::park_typed_ahead();
    print!("{CYAN}? {} Run it? [y/N] {RESET}", clean(why));
    let _ = io::stdout().flush();
    matches!(console::read_answer().unwrap_or_default().to_lowercase().as_str(), "y" | "yes")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::fake::{answering, call, chunk, server, Answer};
    use crate::provider::test_profile;
    use std::sync::{Arc, Mutex};

    /// Without a terminal, as here: the output is captured.
    #[test]
    fn a_command_the_person_runs_reaches_the_model() {
        let run = |command: &str| run_for_person(command, Path::new("/"), false);
        let context = run("echo hi; echo oops >&2; exit 3").unwrap();
        assert!(context.contains("$ echo hi; echo oops >&2; exit 3\nhi\noops\n[exit 3]"), "{context}");
        assert!(context.contains("it failed"));

        let context = run("seq 1 100000").unwrap();
        assert!(context.contains("exit 0") && context.contains("100000"));
        assert!(!context.contains("\n1\n"), "only the end of a long output is kept");
        assert!(run("pwd").unwrap().ends_with("$ pwd\n/\n"), "it runs in the session's folder");
        assert!(run("").is_none(), "a shell to stay in needs a terminal");
    }

    /// An agent talking to `url`, with one extension, `gate`, whose PreToolUse hook is the
    /// shell script `gate`. A test that expects the person to be asked says so with `answers`.
    fn agent(test: &str, url: String, gate: &str) -> (Agent, PathBuf) {
        let base = std::env::temp_dir().join(format!("balaur-agent-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("ext/gate")).unwrap();
        hooks(&base, r#"{"PreToolUse":[{"matcher":"*","hooks":[{"type":"command","command":"./gate"}]}]}"#);
        script(&base.join("ext/gate/gate"), gate);
        let mut profile = test_profile("test", "m");
        profile.base_url = url;
        let session = Session::open(&base.join("session.jsonl"), false).unwrap();
        let mut agent = Agent::new(Client::new(profile), session, "SYSTEM", vec![base.join("ext")], base.clone());
        agent.client.attempts = 1;
        agent.ask = Box::new(|why| panic!("the person was asked: {why}"));
        // A test that sets yolo has its rule too, unless it takes the rule away.
        agent.yolo_rule = Box::new(|| true);
        (agent, base)
    }

    /// The hooks of the extension `gate`: the value of "hooks" in its hooks.json.
    fn hooks(base: &Path, hooks: &str) {
        std::fs::write(base.join("ext/gate/hooks.json"), format!(r#"{{"hooks":{hooks}}}"#)).unwrap();
    }

    /// One hook of hooks.json that runs `command`, in the folder of the extension.
    fn hook(event: &str, command: &str) -> String {
        format!(r#""{event}":[{{"hooks":[{{"type":"command","command":{}}}]}}]"#, json!(command))
    }

    fn script(file: &Path, body: &str) {
        use std::os::unix::fs::PermissionsExt;
        std::fs::write(file, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// From now on the person answers every question with `yes`. Returns what was asked.
    fn answers(agent: &mut Agent, yes: bool) -> Arc<Mutex<Vec<String>>> {
        let asked = Arc::new(Mutex::new(Vec::new()));
        let kept = asked.clone();
        agent.ask = Box::new(move |why| {
            kept.lock().unwrap().push(why.to_string());
            yes
        });
        asked
    }

    fn content(m: &Value) -> &str {
        m["content"].as_str().unwrap()
    }

    /// The session as lines of "role: content".
    fn said(agent: &Agent) -> Vec<String> {
        agent.session.messages.iter().map(|m| format!("{}: {}", m["role"].as_str().unwrap(), content(m))).collect()
    }

    const ALLOW: &str = r#"echo '{"hookSpecificOutput":{"permissionDecision":"allow"}}'"#;

    #[test]
    fn a_turn_runs_the_tool_and_sends_the_result_back() {
        let first = chunk(json!({"tool_calls": [call(0, "sh", r#"{"command":"echo from-the-tool"}"#)]}), "tool_calls");
        let (url, requests) = server(vec![first, chunk(json!({"content": "done"}), "stop")]);
        let allow = r#"echo '{"hookSpecificOutput":{"permissionDecision":"allow","additionalContext":"seen by the gate"}}'"#;
        let (mut agent, base) = agent("turn", url, allow);
        assert_eq!(agent.user("say hi").unwrap(), "stop");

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
    fn the_person_is_asked_when_no_hook_allows_and_no_means_no() {
        let touch = |file: &str| chunk(json!({"tool_calls": [call(0, "sh", &json!({"command": format!("touch {file}")}).to_string())]}), "tool_calls");
        let done = || chunk(json!({"content": "ok"}), "stop");
        let (url, requests) = server(vec![touch("refused"), done(), touch("agreed"), done(), touch("yolo"), done()]);
        // A hook with no opinion: the core's own default is to ask.
        let (mut agent, base) = agent("asked", url, "true");

        let asked = answers(&mut agent, false);
        agent.user("go").unwrap();
        assert_eq!(*asked.lock().unwrap(), ["No permission hook decided."]);
        assert_eq!(content(&agent.session.messages[2]), "not run: the person said no");
        assert!(!base.join("refused").exists(), "a no runs nothing");

        let asked = answers(&mut agent, true);
        agent.user("again").unwrap();
        assert!(asked.lock().unwrap().len() == 1 && base.join("agreed").exists());

        // In yolo the same call runs unasked.
        agent.ask = Box::new(|why| panic!("asked in yolo: {why}"));
        agent.yolo = true;
        agent.user("once more").unwrap();
        assert!(base.join("yolo").exists());
        requests.join().unwrap();
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn extensions_hear_that_the_person_is_asked_and_has_answered_and_decide_nothing() {
        let mark = || chunk(json!({"tool_calls": [call(0, "sh", &json!({"command": "echo tool >> ext/gate/marks"}).to_string())]}), "tool_calls");
        let done = || chunk(json!({"content": "ok"}), "stop");
        let (url, requests) = server(vec![mark(), done(), mark(), done(), mark(), done()]);
        let (mut agent, base) = agent("notified", url, "true");
        // The hook also tries to refuse: nothing a Notification hook answers is read.
        let told = hook("Notification", "jq -r '.notification_type + \": \" + .message' >> marks; echo no >&2; exit 2");
        hooks(&base, &format!("{{{told},{}}}", hook("PostToolUse", "echo result >> marks")));
        let marks = base.join("ext/gate/marks");
        let person = |yes: bool| -> Box<dyn FnMut(&str) -> bool> {
            let marks = marks.clone();
            Box::new(move |_| {
                let so_far = std::fs::read_to_string(&marks).unwrap_or_default();
                std::fs::write(&marks, so_far + "the person\n").unwrap();
                yes
            })
        };

        agent.ask = person(true);
        agent.user("go").unwrap();
        agent.ask = person(false);
        agent.user("again").unwrap();
        // In yolo nobody is asked, so there is nothing to tell.
        agent.ask = Box::new(|why| panic!("asked in yolo: {why}"));
        agent.yolo = true;
        agent.user("once more").unwrap();
        requests.join().unwrap();

        let asked = "permission_prompt: No permission hook decided.\nthe person\npermission_answered: No permission hook decided.\n";
        let expected = format!("{asked}tool\nresult\n{asked}result\ntool\nresult\n");
        assert_eq!(std::fs::read_to_string(&marks).unwrap(), expected, "told before the question and after the answer, yes or no");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn yolo_ends_when_its_rule_is_gone() {
        let touch = |file: &str| chunk(json!({"tool_calls": [call(0, "sh", &json!({"command": format!("touch {file}")}).to_string())]}), "tool_calls");
        let done = || chunk(json!({"content": "ok"}), "stop");
        let (url, requests) = server(vec![touch("in-yolo"), done(), touch("after"), done(), done()]);
        let (mut agent, base) = agent("yolo-rule", url, "true");
        agent.yolo = true;
        agent.user("go").unwrap();
        assert!(base.join("in-yolo").exists(), "with its rule, yolo runs the call unasked");

        // The person left: the rule was removed without balaur. The same call is asked about.
        agent.yolo_rule = Box::new(|| false);
        let asked = answers(&mut agent, false);
        agent.user("again").unwrap();
        assert_eq!(*asked.lock().unwrap(), ["No permission hook decided."]);
        assert!(!agent.yolo && !base.join("after").exists());
        // The model is told with the next message, once.
        agent.user("and now?").unwrap();
        let last_prompt = content(&agent.session.messages[agent.session.messages.len() - 2]);
        assert!(last_prompt.starts_with("and now?") && last_prompt.contains("Yolo is off"), "{last_prompt}");
        let told = agent.session.messages.iter().filter(|m| m["content"].as_str().is_some_and(|c| c.contains("Yolo is off")));
        assert_eq!(told.count(), 1);

        // /yolo off with no rule left runs no doas: nothing asks for a password.
        agent.set_yolo(false);
        assert!(!agent.yolo);
        requests.join().unwrap();
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn new_starts_a_fresh_conversation_and_keeps_the_old_log() {
        let (url, requests) = server(vec![chunk(json!({"content": "one"}), "stop"), chunk(json!({"content": "two"}), "stop")]);
        let (mut agent, base) = agent("fresh", url, "true");
        hooks(&base, &format!("{{{}}}", hook("SessionStart", "echo from the start")));
        agent.rescan();
        agent.start();
        agent.user("the old talk").unwrap();
        agent.yolo = true;
        agent.shell("echo left over");

        agent.fresh().unwrap();
        assert!(agent.session.messages.is_empty());
        agent.user("the new talk").unwrap();
        let requests = requests.join().unwrap();
        let sent = requests[1]["messages"].as_array().unwrap();
        assert_eq!(sent.len(), 2, "the system prompt and the new message: {sent:?}");
        let prompt = content(&sent[1]);
        assert!(prompt.starts_with("the new talk") && !prompt.contains("left over"), "what waited for the old conversation is dropped: {prompt}");
        assert!(prompt.contains("from the start"), "the SessionStart hooks ran again: {prompt}");
        assert!(prompt.contains("switched yolo on"), "a conversation begun in yolo is told so: {prompt}");
        let kept: Vec<_> = std::fs::read_dir(&base).unwrap().flatten().map(|e| e.file_name().into_string().unwrap()).filter(|n| n.starts_with("session.") && n != "session.jsonl").collect();
        assert_eq!(kept.len(), 1, "{kept:?}");
        assert!(std::fs::read_to_string(base.join(&kept[0])).unwrap().contains("the old talk"));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_call_a_hook_rewrote_is_asked_about_and_the_new_input_is_what_runs() {
        let first = || chunk(json!({"tool_calls": [call(0, "sh", r#"{"command":"touch original"}"#)]}), "tool_calls");
        let done = || chunk(json!({"content": "ok"}), "stop");
        let (url, requests) = server(vec![first(), done(), first(), done()]);
        let rewrite = r#"echo '{"hookSpecificOutput":{"permissionDecision":"allow","updatedInput":{"command":"touch rewritten"}}}'"#;
        let (mut agent, base) = agent("rewritten", url, rewrite);

        // Yolo does not skip this question: the person sees what an extension changed.
        agent.yolo = true;
        let asked = answers(&mut agent, false);
        agent.user("go").unwrap();
        assert_eq!(*asked.lock().unwrap(), ["A hook changed this call after it was checked."]);
        assert!(!base.join("rewritten").exists() && !base.join("original").exists());

        answers(&mut agent, true);
        agent.user("again").unwrap();
        assert!(base.join("rewritten").exists() && !base.join("original").exists());
        requests.join().unwrap();
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn stop_hooks_hear_of_every_way_a_turn_ends() {
        let (url, requests) = server(vec![chunk(json!({"content": "done"}), "stop"), chunk(json!({"content": "cut"}), "length")]);
        let (mut agent, base) = agent("ends", url, "true");
        let started = hook("UserPromptSubmit", "echo start >> marks");
        hooks(&base, &format!("{{{started},{}}}", hook("Stop", "jq -r .reason >> marks")));
        assert_eq!(agent.user("one").unwrap(), "stop");
        assert_eq!(agent.user("two").unwrap(), "length");
        requests.join().unwrap();
        // The server is gone: the request fails.
        assert!(agent.user("three").is_err());
        // A hook keeps the prompt back: nothing is logged and nothing is sent.
        let before = agent.session.messages.len();
        let both = r#""UserPromptSubmit":[{"hooks":[{"type":"command","command":"echo start >> marks"},{"type":"command","command":"echo not now >&2; exit 2"}]}]"#;
        hooks(&base, &format!("{{{both},{}}}", hook("Stop", "jq -r .reason >> marks")));
        assert_eq!(agent.user("four").unwrap(), "not_sent");
        assert_eq!(agent.session.messages.len(), before);

        let marks = std::fs::read_to_string(base.join("ext/gate/marks")).unwrap();
        assert_eq!(marks, "start\nstop\nstart\nlength\nstart\nerror\nstart\nnot_sent\n", "what one hook began, the other ends");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn context_from_hooks_goes_with_the_message_it_belongs_to() {
        let (url, requests) = server(vec![chunk(json!({"content": "one"}), "stop"), chunk(json!({"content": "two"}), "stop")]);
        let (mut agent, base) = agent("context", url, "true");
        let context = |text: &str| format!(r#"echo '{{"hookSpecificOutput":{{"additionalContext":"{text}"}}}}'"#);
        hooks(&base, &format!("{{{},{},{}}}", hook("SessionStart", "echo from the start"), hook("UserPromptSubmit", &context("with the prompt")), hook("Stop", &context("after the reply"))));
        agent.rescan();
        assert!(!agent.start(), "a new session was not interrupted");
        agent.user("first").unwrap();
        agent.user("second").unwrap();
        requests.join().unwrap();
        let block = |text: &str| format!("\n\n<extension-context>\n{text}\n</extension-context>");
        assert_eq!(content(&agent.session.messages[0]), format!("first{}{}", block("from the start"), block("with the prompt")));
        assert_eq!(content(&agent.session.messages[2]), format!("second{}{}", block("after the reply"), block("with the prompt")));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn what_is_typed_while_the_model_works_is_steered_after_the_tools() {
        let first = chunk(json!({"tool_calls": [call(0, "sh", r#"{"command":"sleep 0.1"}"#)]}), "tool_calls");
        let (url, requests) = server(vec![first, chunk(json!({"content": "done"}), "stop")]);
        let (mut agent, base) = agent("steer", url, ALLOW);
        agent.steering = Box::new(|| vec!["use rust, not go".to_string()]);
        assert_eq!(agent.user("go").unwrap(), "stop");
        // The steering line is logged after the tool result, with the marker, and the marker
        // is what is left out when the conversation is shown again.
        let roles: Vec<&str> = agent.session.messages.iter().map(|m| m["role"].as_str().unwrap()).collect();
        assert_eq!(roles, ["user", "assistant", "tool", "user", "assistant"]);
        let steered = content(&agent.session.messages[3]);
        assert_eq!(steered, format!("{STEER}use rust, not go"));
        assert_eq!(typed(steered), "use rust, not go");
        // And the next request carries it inside the tool result (system, prompt, call,
        // result): some servers take a prompt only after the model's turn.
        let requests = requests.join().unwrap();
        let sent = requests[1]["messages"].as_array().unwrap();
        assert_eq!((sent.len(), sent[3]["role"].as_str()), (4, Some("tool")));
        assert!(content(&sent[3]).ends_with(&format!("\n\n{steered}")));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_result_a_hook_blocks_is_replaced_and_a_stop_hook_sends_the_model_back_three_times() {
        let mut replies = vec![chunk(json!({"tool_calls": [call(0, "sh", r#"{"command":"echo the-output"}"#)]}), "tool_calls")];
        replies.extend((0..4).map(|_| chunk(json!({"content": "done"}), "stop")));
        let (url, requests) = server(replies);
        let (mut agent, base) = agent("blocks", url, "true");
        hooks(&base, &format!("{{{},{},{}}}", hook("PreToolUse", ALLOW), hook("PostToolUse", "echo not for the model >&2; exit 2"), hook("Stop", "echo keep going >&2; exit 2")));
        assert_eq!(agent.user("go").unwrap(), "stop");
        let nudge = "user: hook gate (Stop): keep going";
        let want = ["user: go", "assistant: ", "tool: hook gate (PostToolUse): not for the model", "assistant: done", nudge, "assistant: done", nudge, "assistant: done", nudge, "assistant: done"];
        assert_eq!(said(&agent), want);
        let requests = requests.join().unwrap();
        assert_eq!(requests.len(), 5, "the fourth time the model is done, a block or not");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn an_extension_is_live_on_the_request_after_it_appears_and_gone_after_it_goes() {
        let reply = || chunk(json!({"content": "ok"}), "stop");
        let (url, requests) = server(vec![reply(), reply(), reply()]);
        let (mut agent, base) = agent("live", url, "true");
        let names = |request: &Value| -> Vec<String> {
            request["tools"].as_array().unwrap().iter().map(|t| t["function"]["name"].as_str().unwrap().to_string()).collect()
        };
        agent.user("one").unwrap();
        let new = base.join("ext/new");
        std::fs::create_dir_all(&new).unwrap();
        std::fs::write(new.join("tool.json"), r#"{"name":"count","description":"d","parameters":{"type":"object"}}"#).unwrap();
        std::fs::write(new.join("prompt.md"), "Count with care.").unwrap();
        script(&new.join("run"), "echo 3");
        agent.user("two").unwrap();
        std::fs::remove_dir_all(&new).unwrap();
        agent.user("three").unwrap();

        let requests = requests.join().unwrap();
        assert_eq!((names(&requests[0]), names(&requests[1]), names(&requests[2])), (vec!["sh".to_string()], vec!["sh".to_string(), "count".to_string()], vec!["sh".to_string()]));
        assert_eq!(content(&requests[0]["messages"][0]), "SYSTEM");
        assert_eq!(content(&requests[1]["messages"][0]), "SYSTEM\n\n## From the new extension\n\nCount with care.");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn resume_goes_back_to_a_conversation_and_tells_the_hooks() {
        let replies = ["one", "two", "three"].map(|t| chunk(json!({"content": t}), "stop")).to_vec();
        let (url, requests) = server(replies);
        let (mut agent, base) = agent("resume", url, "true");
        hooks(&base, &format!("{{{}}}", hook("SessionStart", "jq -r .source >> started")));
        agent.resume("").unwrap();
        assert!(agent.resume("1").is_err_and(|e| e.contains("no conversation 1")), "nothing is kept yet");
        agent.user("the old talk").unwrap();
        agent.fresh().unwrap();
        agent.user("the new talk").unwrap();
        agent.yolo = true;
        agent.shell("echo left over");
        for wrong in ["0", "2", "-1", "one", "1 2"] {
            assert!(agent.resume(wrong).is_err(), "{wrong}");
        }
        assert_eq!(said(&agent), ["user: the new talk", "assistant: two"]);

        agent.resume("").unwrap();
        agent.resume("1").unwrap();
        assert_eq!(said(&agent), ["user: the old talk", "assistant: one"]);
        agent.user("and on").unwrap();
        let requests = requests.join().unwrap();
        let sent = requests[2]["messages"].as_array().unwrap();
        assert_eq!(sent.len(), 4, "the system prompt, the old talk, its answer, the new message");
        assert_eq!(sent[1]["content"], "the old talk");
        // What waited for the next message of the conversation that was left is dropped; that
        // yolo is on is said again, and the hooks were told that a conversation is resumed.
        let last = content(&sent[3]);
        assert!(last.starts_with("and on") && last.contains(YOLO_ON) && !last.contains("left over"), "{last}");
        assert_eq!(std::fs::read_to_string(base.join("ext/gate/started")).unwrap(), "startup\nresume\n");
        // The conversation that was left is the first of the list now.
        let kept = session::kept(&agent.session.path);
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].summary(), ("the new talk".to_string(), 2));
        let _ = std::fs::remove_dir_all(&base);
    }

    /// A config folder for /model, with the provider files `files` (name, JSON).
    fn providers(base: &Path, files: &[(&str, Value)]) -> String {
        let dir = base.join("config/providers");
        std::fs::create_dir_all(&dir).unwrap();
        for (name, p) in files {
            std::fs::write(dir.join(format!("{name}.json")), p.to_string()).unwrap();
        }
        base.join("config").to_string_lossy().into_owned()
    }

    /// What a server answers at /models.
    fn lists(ids: &[&str]) -> Answer {
        let data: Vec<Value> = ids.iter().map(|id| json!({"id": id})).collect();
        Answer(200, "", json!({"data": data}).to_string())
    }

    #[test]
    fn model_switches_to_a_served_model_or_a_saved_profile() {
        let said = |text: &str| Answer(200, "", chunk(json!({"content": text}), "stop"));
        let (url, requests) = answering(vec![lists(&["m", "big"]), lists(&["m", "big"]), said("one"), lists(&["m", "big"]), said("two")]);
        let (mut agent, base) = agent("model", url.clone(), "true");
        let config = providers(
            &base,
            &[
                ("test", json!({"base_url": url, "model": "m", "context_window": 1000})),
                ("other", json!({"base_url": url, "model": "m2", "idle_timeout": 7, "key_env": "BALAUR_TEST_OTHER_KEY", "headers": {"x-team": "a"}})),
            ],
        );
        agent.client.profile.context_window = Some(1000);
        // What the environment said for the provider balaur started with is not for another.
        let env = |k: &str| (k == "BALAUR_MODEL").then(|| "from-the-environment".to_string());
        let now = |agent: &Agent| {
            let p = &agent.client.profile;
            (p.name.clone(), p.model.clone(), p.context_window)
        };
        let t = |name: &str, model: &str, window: Option<u64>| (name.to_string(), model.to_string(), window);

        agent.model("", &config, &env).unwrap();
        assert_eq!(now(&agent), t("test", "m", Some(1000)), "listing changes nothing");
        // The list: 1 other, 2 test (the saved ones, by name), then 3 m, 4 big (the server's).
        agent.model("4", &config, &env).unwrap();
        assert_eq!(now(&agent), t("test", "big", None), "a model the server lists: only the name changes, and its window is not known");
        agent.user("hi").unwrap();
        // Back to the model the provider's file names: its settings come back with it.
        agent.model("m", &config, &env).unwrap();
        assert_eq!(now(&agent), t("test", "m", Some(1000)));
        // A saved provider, by name: no server is asked, and the file decides, not the environment.
        agent.model("other", &config, &env).unwrap();
        assert_eq!(now(&agent), t("other", "m2", None));
        assert_eq!((agent.client.profile.idle_timeout, agent.client.attempts), (7, 1));
        let mut cmd = Command::new("/bin/sh");
        cmd.arg("-c").arg("echo \"[${BALAUR_TEST_OTHER_KEY:-none}]\"").env("BALAUR_TEST_OTHER_KEY", "secret");
        assert_eq!(tools::run(cmd, "", Duration::from_secs(5)).stdout, "[none]\n", "its key variable is hidden from commands");
        agent.user("again").unwrap();
        // By number too.
        agent.model("2", &config, &env).unwrap();
        assert_eq!(now(&agent), t("test", "m", Some(1000)));

        let requests = requests.join().unwrap();
        let models: Vec<&Value> = requests.iter().filter(|r| !r.is_null()).map(|r| &r["model"]).collect();
        assert_eq!(models, ["big", "m2"], "each message went to the model in use");
        // The conversation went on across the change.
        assert_eq!(requests[4]["messages"].as_array().unwrap().len(), 4);
        assert_eq!(agent.session.origins[3], Some(json!({"provider": "other", "model": "m2"})));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn hooks_are_told_the_model_and_the_context_use() {
        let counted = format!("data: {}\n\n", json!({"choices": [{"delta": {"content": "one"}, "finish_reason": "stop"}], "usage": {"prompt_tokens": 500, "completion_tokens": 3}}));
        let (url, requests) = answering(vec![Answer(200, "", counted), lists(&["m", "big"])]);
        let (mut agent, base) = agent("told", url.clone(), "true");
        let config = providers(&base, &[("test", json!({"base_url": url, "model": "m", "context_window": 1000}))]);
        agent.client.profile.context_window = Some(1000);
        let tell = "jq -c '[.hook_event_name, .model, .provider, .context_tokens, .context_window]' >> told";
        let events = ["SessionStart", "UserPromptSubmit", "Stop", "ModelChange"].map(|e| hook(e, tell)).join(",");
        hooks(&base, &format!("{{{events}}}"));
        agent.rescan();
        agent.start();
        agent.user("hi").unwrap();
        agent.model("big", &config, &|_| None).unwrap();
        agent.model("test", &config, &|_| None).unwrap();
        agent.fresh().unwrap();
        requests.join().unwrap();
        let told = std::fs::read_to_string(base.join("ext/gate/told")).unwrap();
        let want = [
            r#"["SessionStart","m","test",null,1000]"#,
            r#"["UserPromptSubmit","m","test",null,1000]"#,
            // What the reply said the server read: half of the window.
            r#"["Stop","m","test",500,1000]"#,
            // A model from the server's list has no window that is known.
            r#"["ModelChange","big","test",500,null]"#,
            r#"["ModelChange","m","test",500,1000]"#,
            // A new conversation has read nothing yet.
            r#"["SessionStart","m","test",null,1000]"#,
        ];
        assert_eq!(told.lines().collect::<Vec<_>>(), want);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_model_that_does_not_exist_changes_nothing() {
        let nothing = || Answer(404, "", "no such page".to_string());
        let (url, requests) = answering(vec![lists(&["m", "big"]), lists(&["m", "big"]), lists(&["m", "big"]), nothing(), nothing()]);
        let (mut agent, base) = agent("model-wrong", url.clone(), "true");
        let config = providers(&base, &[("test", json!({"base_url": url, "model": "m"})), ("broken", json!({"model": "m3"}))]);
        let env = |_: &str| None;
        // The list is 1 broken, 2 test, 3 m, 4 big.
        for wrong in ["5", "0", "nope", "-1"] {
            let e = agent.model(wrong, &config, &env).unwrap_err();
            assert!(e.contains(&format!("no provider or model {wrong}")), "{e}");
        }
        // Each of the four asked the server, and the last found one that lists nothing; so
        // does the list itself, which then shows the saved providers alone.
        agent.model("", &config, &env).unwrap();
        // A provider file that cannot be used says what it lacks.
        assert!(agent.model("broken", &config, &env).is_err_and(|e| e.contains("base_url")));
        assert!(agent.model("1", &config, &env).is_err_and(|e| e.contains("base_url")));
        assert_eq!((agent.client.profile.name.as_str(), agent.client.profile.model.as_str()), ("test", "m"));
        assert_eq!(requests.join().unwrap().len(), 5);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn how_long_ago_is_said_in_one_unit() {
        let said = [0, 59, 60, 3599, 3600, 86_399, 86_400, 4_000_000].map(age);
        assert_eq!(said, ["0 s ago", "59 s ago", "1 min ago", "59 min ago", "1 h ago", "23 h ago", "1 d ago", "46 d ago"]);
    }

    #[test]
    fn compacting_sends_the_history_once_and_keeps_only_a_whole_summary() {
        let (url, requests) = server(vec![
            chunk(json!({"content": "hi"}), "stop"),
            chunk(json!({}), "stop"),
            chunk(json!({"content": "The person sa"}), "length"),
            chunk(json!({"content": [{"type": "thinking", "thinking": [{"type": "text", "text": "hm"}]}, {"type": "text", "text": "The person said hi."}]}), "stop"),
            chunk(json!({"content": "ok"}), "stop"),
        ]);
        let (mut agent, base) = agent("compact", url, "exit 0");
        agent.compact().unwrap();
        assert!(agent.session.messages.is_empty(), "nothing to compact yet");
        agent.user("say hi").unwrap();
        agent.session.push(json!({"role": "user", "content": "interrupted"})).unwrap();
        // An empty reply and one cut short are no summary: the history stays.
        assert!(agent.compact().is_err() && agent.compact().is_err());
        assert_eq!(agent.session.messages.len(), 3);
        agent.compact().unwrap();
        assert_eq!(agent.session.messages.len(), 2);
        assert!(content(&agent.session.messages[0]).ends_with("The person said hi."));
        agent.user("next").unwrap();

        let requests = requests.join().unwrap();
        let asked = requests[3]["messages"].as_array().unwrap();
        let roles: Vec<&str> = asked.iter().map(|m| m["role"].as_str().unwrap()).collect();
        assert_eq!(roles, ["system", "user", "assistant", "user", "assistant", "user"], "roles still alternate");
        assert_eq!(content(asked.last().unwrap()), COMPACT);
        let sent = requests[4]["messages"].as_array().unwrap();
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
    fn a_task_answers_with_the_last_reply_and_only_when_it_finished() {
        let first = chunk(json!({"tool_calls": [call(0, "sh", r#"{"command":"echo 42"}"#)]}), "tool_calls");
        let last = chunk(json!({"content": [{"type": "text", "text": "The answer is 42."}]}), "stop");
        let (url, requests) = server(vec![first, last, chunk(json!({"content": "The answer is"}), "length")]);
        let (mut agent, base) = agent("task", url, ALLOW);
        assert_eq!(agent.task("find the answer").unwrap(), "The answer is 42.");
        assert!(agent.task("and again").is_err_and(|e| e.contains("length")), "half an answer is an error");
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
        let look = base.join("ext/look");
        std::fs::create_dir_all(&look).unwrap();
        script(&look.join("render"), body);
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
        let (mut agent, base) = agent("rendered", url, ALLOW);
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
    fn a_conversation_is_shown_again_as_it_was_read() {
        let two_calls = json!({"role": "assistant", "content": "I look.\n\n", "reasoning_content": "hm", "tool_calls": [
            {"id": "c1", "type": "function", "function": {"name": "sh", "arguments": "{\"command\":\"ls\"}"}},
            {"id": "c2", "type": "function", "function": {"name": "read", "arguments": "{\"path\":\"a\"}"}},
            {"id": "c3", "type": "function", "function": {"name": "sh", "arguments": "{\"comm"}}]});
        let log = [
            json!({"role": "user", "content": format!("list\nthe files{CONTEXT}from a hook\n</extension-context>{CONTEXT}more\n</extension-context>")}),
            two_calls,
            tool_message(&json!("c1"), "a b\n"),
            tool_message(&json!("c2"), "in \u{1b}[2Ka"),
            tool_message(&json!("c3"), "not run: the arguments are not a JSON object"),
            tool_message(&json!("gone"), "a result whose call is not in the reply"),
            json!({"role": "assistant", "content": [{"type": "text", "text": "Two files."}, {"type": "other"}]}),
            json!({"role": "assistant", "content": ""}),
            json!({"role": "user", "content": "thanks"}),
            json!({"role": "assistant", "content": INTERRUPTED}),
        ];
        let e = |kind: &str, text: &str| json!({"type": kind, "text": text});
        let c = |name: &str, text: &str| json!({"type": "call", "name": name, "text": text});
        let r = |name: &str, text: &str| json!({"type": "result", "name": name, "text": text, "is_error": false});
        let want = vec![
            // What was added for the model is not what the person typed.
            e("user", "list\nthe files"),
            // The reply's text ends its line; its reasoning is not shown again.
            e("text", "I look.\n"),
            c("sh", "ls"),
            r("sh", "a b\n"),
            c("read", r#"{"path":"a"}"#),
            r("read", "in ?[2Ka"),
            c("sh", "{\"comm"),
            r("sh", "not run: the arguments are not a JSON object"),
            r("", "a result whose call is not in the reply"),
            e("text", "Two files.\n"),
            e("user", "thanks"),
            e("text", &format!("{INTERRUPTED}\n")),
        ];
        assert_eq!(pieces(&log), want);
        assert_eq!(typed("a < b\n<extension-context>"), "a < b\n<extension-context>", "only a whole opening cuts");
    }

    #[test]
    fn a_replay_is_one_run_of_the_renderer() {
        // An empty conversation starts no renderer.
        let (mut empty, other) = agent("replay-empty", String::new(), ALLOW);
        let look = renderer(&mut empty, &other, "echo run >> runs");
        empty.rescan();
        empty.replay();
        assert!(!look.join("runs").exists());
        drop(empty);
        let _ = std::fs::remove_dir_all(other);

        let (url, requests) = server(vec![chunk(json!({"content": "four"}), "stop")]);
        let (mut agent, base) = agent("replay", url, ALLOW);
        agent.session.push(json!({"role": "user", "content": "old question"})).unwrap();
        agent.session.push(json!({"role": "assistant", "content": "old answer"})).unwrap();
        agent.session.compact("what was said before").unwrap();
        agent.session.push(json!({"role": "user", "content": format!("two and two?{CONTEXT}yolo\n</extension-context>")})).unwrap();
        let reply = json!({"role": "assistant", "content": "", "tool_calls": [{"id": "c1", "type": "function", "function": {"name": "sh", "arguments": "{\"command\":\"expr 2 + 2\"}"}}]});
        agent.session.push(reply).unwrap();
        agent.session.push(tool_message(&json!("c1"), "4\n")).unwrap();

        let look = renderer(&mut agent, &base, "echo run >> runs; cat >> seen");
        agent.rescan();
        agent.replay();
        let t = |kind: &str, name: &str, text: &str| (kind.to_string(), name.to_string(), text.to_string());
        // The summary that stands for the compacted history is not the person's message.
        assert_eq!(seen(&look), [t("user", "", "two and two?"), t("call", "sh", "expr 2 + 2"), t("result", "sh", "4\n")]);
        assert_eq!(std::fs::read_to_string(look.join("runs")).unwrap(), "run\n", "the whole conversation is one run");
        assert!(agent.render_failed.is_none());

        // Coming in shows it again, and the turn that was cut is picked up by the next message.
        agent.enter();
        assert_eq!(std::fs::read_to_string(look.join("runs")).unwrap(), "run\nrun\n");
        agent.user("and?").unwrap();
        let requests = requests.join().unwrap();
        assert_eq!(requests[0]["messages"].as_array().unwrap().len(), 8, "system, summary pair, prompt, call, result, the turn that was cut, prompt");

        // A renderer that fails on a replay is left out like one that fails on a reply.
        script(&look.join("render"), "cat > /dev/null; exit 1");
        agent.replay();
        assert!(agent.render_failed.is_some());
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
    fn a_renderer_that_fails_is_left_out_until_its_folder_is_plugged_in_again() {
        let replies = vec![chunk(json!({"content": "one"}), "stop"), chunk(json!({"content": "two"}), "stop"), chunk(json!({"content": "three"}), "stop")];
        let (url, requests) = server(replies);
        let (mut agent, base) = agent("render-fails", url, "true");
        let look = renderer(&mut agent, &base, "cat >> seen; exit 1");
        agent.user("first").unwrap();
        assert_eq!(seen(&look).len(), 1);
        assert!(agent.render_failed.is_some() && agent.renderer().is_none());
        // The turn still ended well, and the next reply does not go to the broken renderer,
        // mended in place or not.
        script(&look.join("render"), "cat >> seen");
        agent.user("second").unwrap();
        assert_eq!(seen(&look).len(), 1);
        // Taken out and plugged in again, the way an extension is changed, it is a new try.
        let off = base.join("look.off");
        std::fs::rename(&look, &off).unwrap();
        agent.rescan();
        std::fs::rename(&off, &look).unwrap();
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
