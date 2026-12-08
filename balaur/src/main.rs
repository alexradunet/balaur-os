//! balaur: the agent of Balaur OS. A small core (model client, agent loop, session log, the
//! `sh` tool, an extension host); everything else is an extension.

mod agent;
mod chat;
mod ext;
mod provider;
mod session;
mod setup;
mod tools;

use std::io::{self, BufRead, IsTerminal, Write};
use std::path::PathBuf;

const SYSTEM: &str = include_str!("system.md");

const USAGE: &str = "usage: balaur [--new] [--provider NAME] [--setup] | --providers

Talk to balaur on this console. The session is kept in ~/.balaur/session.jsonl and
resumes where it stopped; --new starts a fresh one (the old file is kept beside it).
Ctrl+D quits.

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
    // Shipped extensions first: a name there can't be taken over by one written later.
    let ext_dirs = vec![repo.join("extensions"), state.join("extensions")];
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;

    let arg = args.iter().position(|a| a == "--provider").and_then(|i| args.get(i + 1).cloned());
    // A first run on the console asks how to reach a model instead of stopping with a message.
    let first_run = arg.is_none() && provider::profiles(&config).is_empty() && io::stdin().is_terminal();
    let name = if first_run || args.iter().any(|a| a == "--setup") {
        setup::run(&config)?
    } else {
        provider::choose(arg, &config)?
    };
    let client = chat::Client::new(provider::profile(&name, &config)?);
    let session = session::Session::open(&state.join("session.jsonl"), fresh)?;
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
