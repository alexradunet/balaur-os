//! balaur: the agent of Balaur OS. A small core (model client, agent loop, session log, the
//! `sh` tool, an extension host); everything else is an extension.

mod agent;
mod anthropic;
mod ext;
mod openai;
mod provider;
mod session;
mod tools;

use std::io::{self, BufRead, Write};
use std::path::PathBuf;

const SYSTEM: &str = include_str!("system.md");

const USAGE: &str = "usage: balaur [--new] [--provider NAME] | --providers

Talk to balaur on this console. The session is kept in ~/.balaur/session.jsonl and
resumes where it stopped; --new starts a fresh one (the old file is kept beside it).
Ctrl+D quits.

The model comes from a provider: anthropic, mistral, mistral-vibe, openai-compatible,
anthropic-compatible, or one you describe in ~/.config/balaur/providers/<name>.json.
--providers lists them and says which are ready. The default is the name written in
~/.config/balaur/provider, else anthropic. API keys go in ~/.config/balaur/keys/<name>.

Environment: BALAUR_PROVIDER, BALAUR_MODEL, BALAUR_BASE_URL (override the provider's),
BALAUR_EFFORT (high) and BALAUR_FALLBACKS (on|off) for Anthropic's API, BALAUR_REPO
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
    let config = format!("{home}/.config/balaur");
    if args.iter().any(|a| a == "--providers") {
        print!("{}", provider::describe(&config));
        return Ok(());
    }
    let var = |k: &str, d: String| std::env::var(k).unwrap_or(d);
    let repo = PathBuf::from(var("BALAUR_REPO", format!("{home}/balaur-os")));
    let state = PathBuf::from(var("BALAUR_HOME", format!("{home}/.balaur")));
    // Shipped extensions first: a name there can't be taken over by one written later.
    let ext_dirs = vec![repo.join("extensions"), state.join("extensions")];
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;

    // --provider NAME, else BALAUR_PROVIDER, else the name in ~/.config/balaur/provider.
    let chosen = args
        .iter()
        .position(|a| a == "--provider")
        .and_then(|i| args.get(i + 1).cloned())
        .or_else(|| std::env::var("BALAUR_PROVIDER").ok())
        .or_else(|| std::fs::read_to_string(format!("{config}/provider")).ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "anthropic".to_string());
    let profile = provider::profile(&chosen, &config)?;
    let model_line = format!("{} via {}", profile.model, profile.name);
    let provider: Box<dyn provider::Provider> = match profile.protocol.as_str() {
        "anthropic" => Box::new(anthropic::Anthropic::new(profile)),
        _ => Box::new(openai::OpenAi::new(profile)),
    };
    let exts = ext::scan(&ext_dirs);
    let mut tools = vec![tools::sh_definition()];
    tools.extend(exts.iter().filter_map(|e| e.tool.clone()));
    let system = agent::system_prompt(SYSTEM, &exts);
    let session = session::Session::open(&state.join("session.jsonl"), &system, &tools, fresh)?;
    let resumed = !session.messages.is_empty();
    let names: Vec<&str> = exts.iter().map(|e| e.name.as_str()).collect();
    println!(
        "balaur · {model_line} · {} session · extensions: {}",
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
