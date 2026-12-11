//! balaur: the agent of Balaur OS. A small core (model client, agent loop, session log, the
//! `sh` tool, an extension host); everything else is an extension.

// An agent edits this program. Whatever it writes, the compiler keeps checking memory safety.
#![forbid(unsafe_code)]

mod agent;
mod chat;
mod console;
mod ext;
mod provider;
mod render;
mod session;
mod setup;
mod tmux;
mod tools;

use std::io::{self, IsTerminal, Write};
use std::path::{Path, PathBuf};

/// Where the installer puts the extensions shipped with the system. The folder belongs to
/// root, so the agent can't rewrite the permission gate it is checked by; changing a shipped
/// extension takes `doas`, and so the person's password.
const SHIPPED: &str = "/usr/local/share/balaur/extensions";

const SYSTEM: &str = include_str!("system.md");

const USAGE: &str = "usage: balaur [--new] [--safe] [--provider NAME] [--setup] | --providers

Talk to balaur on this console. The session is kept in ~/.balaur/session.jsonl and
resumes where it stopped; --new starts a fresh one (the old file is kept beside it).
Ctrl+D quits; Ctrl+C stops the command that is running. Typed at the prompt, /yolo runs
every tool call without asking and gives root without a password (doas asks for it once);
/yolo off and quitting end it. $ COMMAND runs COMMAND yourself, on the terminal (an editor
works); $ alone is a shell, until you leave it. Inside tmux, what they left on the screen goes
to the model with your next message. $ cd DIR moves the working folder, for you and for the
model's commands. /compact replaces the history with a summary the model writes; it
also runs by itself at 80% of the provider's context_window, when that is set.

--session FILE keeps the session in FILE instead of ~/.balaur/session.jsonl. --task TEXT
runs one task with no prompt and exits: 0 when the model finished, 1 on an error. The final
reply is also written beside the session file (sub1.jsonl: sub1.answer). Together they start
a sub-agent; see skills/sub-agents.md.

--safe starts without the extensions in ~/.balaur/extensions (the ones balaur wrote itself),
for when one of them is broken and blocks every tool call. The shipped ones still load.

balaur talks to any model server that speaks OpenAI-style Chat Completions, hosted or
your own (llama.cpp, vLLM, Ollama). The first run on the console asks for its URL, API key
and model, sends a test prompt, and saves them; --setup asks again. The files are
~/.config/balaur/providers/<name>.json:

  {\"base_url\": \"http://127.0.0.1:9931/v1\", \"model\": \"the-model-name\"}

Optional fields (see skills/providers.md): \"key_env\", \"extra\" (fields added to every
request, such as {\"max_tokens\": 8192}), \"headers\", \"context_window\", \"idle_timeout\"
(seconds, default 300), \"usage\", \"reasoning\", \"about\". If the server needs a key, put
it in ~/.config/balaur/keys/<name> (mode 600). --providers lists them; with several,
choose with --provider NAME or write the name in ~/.config/balaur/provider.

Environment: BALAUR_PROVIDER; BALAUR_MODEL and BALAUR_BASE_URL (override the provider's);
BALAUR_REPO (~/balaur-os); BALAUR_HOME (~/.balaur).";

fn main() {
    if let Err(e) = real_main() {
        eprintln!("balaur: {e}");
        std::process::exit(1);
    }
}

fn real_main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!("{USAGE}");
        return Ok(());
    }
    let fresh = args.iter().any(|a| a == "--new");
    let home = std::env::var("HOME").map_err(|_| "HOME is not set")?;
    let config = format!("{home}/.config/balaur");
    if args.iter().any(|a| a == "--providers") {
        print!("{}", provider::describe(&config));
        return Ok(());
    }
    let var = |k: &str, d: String| std::env::var(k).unwrap_or(d);
    let repo = PathBuf::from(var("BALAUR_REPO", format!("{home}/balaur-os")));
    let state = PathBuf::from(var("BALAUR_HOME", format!("{home}/.balaur")));
    // Shipped extensions first: a name there can't be taken over by one written later. On an
    // installed system they are root's copy; in a development checkout, the repository's.
    let shipped = if Path::new(SHIPPED).is_dir() { PathBuf::from(SHIPPED) } else { repo.join("extensions") };
    let mut ext_dirs = vec![shipped];
    if !args.iter().any(|a| a == "--safe") {
        ext_dirs.push(state.join("extensions"));
    }
    // The folder may already be gone (deleted under a running shell): commands then run at home.
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from(&home));

    let value = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1).cloned());
    let arg = value("--provider");
    // A first run on the console asks how to reach a model instead of stopping with a message.
    let all = provider::profiles(&config);
    let first_run = arg.is_none() && all.is_empty() && io::stdin().is_terminal();
    let name = if first_run || args.iter().any(|a| a == "--setup") {
        setup::run(&config)?
    } else {
        provider::choose(arg, &config, &all, &provider::real_env)?
    };
    let profile = provider::profile(&name, &config, &provider::real_env)?;
    if let Some(key_env) = &profile.key_env {
        let _ = tools::HIDDEN_ENV.set(key_env.clone());
    }
    let client = chat::Client::new(profile);
    let log = value("--session").map(PathBuf::from).unwrap_or_else(|| state.join("session.jsonl"));
    let session = session::Session::open(&log, fresh)?;
    let resumed = !session.messages.is_empty();
    let mut agent = agent::Agent::new(client, session, SYSTEM, ext_dirs, cwd);
    let names: Vec<&str> = agent.exts.iter().map(|e| e.name.as_str()).collect();
    println!(
        "balaur · {} via {} · {} session · extensions: {}",
        agent.client.profile.model,
        agent.client.profile.name,
        if resumed { "resumed" } else { "new" },
        if names.is_empty() { "none".to_string() } else { names.join(", ") }
    );

    // Said, not removed: the rule may belong to another balaur that is running in yolo.
    if agent::yolo_rule_present() {
        println!("[a yolo rule is in place: root needs no password. /yolo off removes it]");
    }
    // A sub-agent: one task, no prompt. The final reply also goes to a file beside the log.
    if let Some(task) = value("--task") {
        agent.start();
        let answer = agent.task(&task)?;
        let file = log.with_extension("answer");
        // Only its owner may read it, like the session log it comes from.
        let write = |f: &Path| {
            use std::io::Write;
            use std::os::unix::fs::OpenOptionsExt;
            std::fs::OpenOptions::new().create(true).write(true).truncate(true).mode(0o600).open(f)?.write_all((answer + "\n").as_bytes())
        };
        write(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        return Ok(());
    }
    if agent.start() {
        println!("[the last turn was interrupted before the model answered; your next message continues from there]");
    }
    loop {
        print!("\n{}› ", if agent.yolo { "yolo " } else { "" });
        let _ = io::stdout().flush();
        let Some(text) = console::read_line() else {
            println!();
            if agent.yolo {
                agent.set_yolo(false);
            }
            return Ok(());
        };
        match text.trim() {
            "" => {}
            "/yolo" => agent.set_yolo(true),
            "/yolo off" => agent.set_yolo(false),
            "/compact" => report(agent.compact()),
            t if t.starts_with('$') => agent.shell(t[1..].trim()),
            _ => report(agent.user(&text)),
        }
    }
}

fn report(r: Result<(), String>) {
    if let Err(e) = r {
        eprintln!("\x1b[31m[error: {}]\x1b[0m", console::clean(&e));
    }
}
