//! balaur: the agent of Balaur OS. A small core (model client, agent loop, session log, the
//! `sh` tool, an extension host); everything else is an extension.

mod agent;
mod anthropic;
mod ext;
mod provider;
mod session;
mod tools;

use std::io::{self, BufRead, Write};
use std::path::PathBuf;

const SYSTEM: &str = include_str!("system.md");

const USAGE: &str = "usage: balaur [--new]

Talk to balaur on this console. The session is kept in ~/.balaur/session.jsonl and
resumes where it stopped; --new starts a fresh one (the old file is kept beside it).
Ctrl+D quits.

Environment: ANTHROPIC_API_KEY (or ~/.config/balaur/anthropic-key), BALAUR_MODEL
(claude-opus-5-5), BALAUR_EFFORT (high), BALAUR_FALLBACKS (on|off), BALAUR_REPO
(~/balaur-os), BALAUR_HOME (~/.balaur).";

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
    let var = |k: &str, d: String| std::env::var(k).unwrap_or(d);
    let repo = PathBuf::from(var("BALAUR_REPO", format!("{home}/balaur-os")));
    let state = PathBuf::from(var("BALAUR_HOME", format!("{home}/.balaur")));
    // Shipped extensions first: a name there can't be taken over by one written later.
    let ext_dirs = vec![repo.join("extensions"), state.join("extensions")];
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;

    let provider: Box<dyn provider::Provider> = match std::env::var("BALAUR_PROVIDER").as_deref() {
        Ok("anthropic") | Err(_) => Box::new(anthropic::Anthropic::from_env(&home)?),
        Ok(other) => return Err(format!("unknown provider {other}: only anthropic exists so far")),
    };
    let exts = ext::scan(&ext_dirs);
    let mut tools = vec![tools::sh_definition()];
    tools.extend(exts.iter().filter_map(|e| e.tool.clone()));
    let system = agent::system_prompt(SYSTEM, &exts);
    let session = session::Session::open(&state.join("session.jsonl"), &system, &tools, fresh)?;
    let resumed = !session.messages.is_empty();
    let names: Vec<&str> = exts.iter().map(|e| e.name.as_str()).collect();
    println!(
        "balaur · {} session · extensions: {}",
        if resumed { "resumed" } else { "new" },
        if names.is_empty() { "none".to_string() } else { names.join(", ") }
    );

    let mut agent = agent::Agent::new(provider, session, ext_dirs, cwd);
    if agent.start() {
        println!("[continuing the turn that was interrupted]");
        report(agent.run_turn());
    }
    let stdin = io::stdin();
    loop {
        print!("\n› ");
        let _ = io::stdout().flush();
        let mut line = String::new();
        if stdin.lock().read_line(&mut line).map_err(|e| e.to_string())? == 0 {
            println!();
            return Ok(());
        }
        let text = line.trim();
        if !text.is_empty() {
            report(agent.user(text));
        }
    }
}

fn report(r: Result<(), String>) {
    if let Err(e) = r {
        eprintln!("\x1b[31m[error: {e}]\x1b[0m");
    }
}
