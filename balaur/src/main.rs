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
resumes where it stopped, with the conversation shown again; --new starts a fresh one (the
old file is kept beside it), and so does /new typed at the prompt. /resume lists the
conversations kept that way, and /resume N goes back to one. Ctrl+D quits; Ctrl+C stops the command that is running.
Typed at the prompt, /yolo runs every tool call without asking and gives root without a
password (doas asks for it once); /yolo off and quitting end it, and so does the removal
of its rule, which the head extension does when you leave. $ COMMAND runs COMMAND
yourself, on the terminal (an editor works); $ alone is a shell, until you leave it. Inside tmux, what they left on the screen goes
to the model with your next message. Each starts in the folder balaur was started in: a cd
ends with its command. /compact replaces the history with a summary the model writes; it
also runs by itself at 80% of the provider's context_window, when that is set.

--session FILE keeps the session in FILE instead of ~/.balaur/session.jsonl. --task TEXT
runs one task with no prompt and exits: 0 when the model finished, 1 on an error or a reply
that stopped early. The final reply is also written beside the session file (sub1.jsonl:
sub1.answer). Together they start a sub-agent; see skills/sub-agents.md.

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
choose with --provider NAME or write the name in ~/.config/balaur/provider. Typed at the
prompt, /model lists the providers and the models the server in use offers, and /model N
or /model NAME changes to one, in the same conversation, until balaur is quit.

Environment: BALAUR_PROVIDER; BALAUR_MODEL and BALAUR_BASE_URL (override the provider's);
BALAUR_REPO (~/balaur-os); BALAUR_HOME (~/.balaur).";

/// The command line, read strictly: an argument balaur does not know is an error and never
/// ignored. A sub-agent started with a misspelt `--session` must not write to another log.
#[derive(Debug, Default, PartialEq)]
struct Args {
    help: bool,
    new: bool,
    safe: bool,
    setup: bool,
    providers: bool,
    provider: Option<String>,
    session: Option<String>,
    task: Option<String>,
}

fn parse(args: &[String]) -> Result<Args, String> {
    let mut out = Args::default();
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        let mut value = || rest.next().cloned().ok_or(format!("{arg} needs a value after it; see balaur --help"));
        match arg.as_str() {
            "-h" | "--help" => out.help = true,
            "--new" => out.new = true,
            "--safe" => out.safe = true,
            "--setup" => out.setup = true,
            "--providers" => out.providers = true,
            "--provider" => out.provider = Some(value()?),
            "--session" => out.session = Some(value()?),
            "--task" => out.task = Some(value()?),
            _ => return Err(format!("unknown argument {arg}; see balaur --help")),
        }
    }
    Ok(out)
}

fn main() {
    if let Err(e) = real_main() {
        // The error may quote a server's answer: its control characters are made harmless.
        eprintln!("balaur: {}", console::clean(&e));
        std::process::exit(1);
    }
}

fn real_main() -> Result<(), String> {
    let args = parse(&std::env::args().skip(1).collect::<Vec<_>>())?;
    if args.help {
        println!("{USAGE}");
        return Ok(());
    }
    let home = std::env::var("HOME").map_err(|_| "HOME is not set")?;
    let config = format!("{home}/.config/balaur");
    if args.providers {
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
    if !args.safe {
        ext_dirs.push(state.join("extensions"));
    }
    // The folder may already be gone (deleted under a running shell): commands then run at home.
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from(&home));

    // A first run on the console asks how to reach a model instead of stopping with a message.
    let all = provider::profiles(&config);
    let first_run = args.provider.is_none() && all.is_empty() && io::stdin().is_terminal();
    let name = if first_run || args.setup {
        setup::run(&config, &mut setup::on_console)?
    } else {
        provider::choose(args.provider, &config, &all, &provider::real_env)?
    };
    let profile = provider::profile(&name, &config, &provider::real_env)?;
    // No command inherits a key: not this profile's, and not another's (/model changes it).
    let named = all.iter().filter_map(|(_, p)| p["key_env"].as_str());
    named.chain(profile.key_env.as_deref()).for_each(tools::hide_env);
    let client = chat::Client::new(profile);
    let log = args.session.map(PathBuf::from).unwrap_or_else(|| state.join("session.jsonl"));
    let session = session::Session::open(&log, args.new)?;
    let resumed = !session.messages.is_empty();
    let mut agent = agent::Agent::new(client, session, SYSTEM, ext_dirs, cwd);
    let names: Vec<&str> = agent.exts.iter().map(|e| e.name.as_str()).collect();
    let banner = format!(
        "balaur · {} via {} · {} session · extensions: {}",
        agent.client.profile.model,
        agent.client.profile.name,
        if resumed { "resumed" } else { "new" },
        if names.is_empty() { "none".to_string() } else { names.join(", ") }
    );
    println!("{}", console::clean(&banner));

    // Said, not removed: the rule may belong to another balaur that is running in yolo.
    if agent::yolo_rule_present() {
        println!("[a yolo rule is in place: root needs no password. /yolo off removes it]");
    }
    // A sub-agent: one task, no prompt. The final reply also goes to a file beside the log.
    if let Some(task) = args.task {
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
    // Queue what is typed while a turn runs, so that a message written during an answer can be
    // steered to the model once the operation running now is over. A sub-agent (--task) has no
    // prompt and returns above; on a pipe there is nothing typed ahead.
    console::start_typed_ahead();
    agent.enter();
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
        // The person may have left and come back while this prompt waited: leaving ends yolo.
        agent.yolo_holds();
        match command(&text) {
            ("", _) => {}
            ("/yolo", "") => agent.set_yolo(true),
            ("/yolo", "off") => agent.set_yolo(false),
            ("/compact", "") => report(agent.compact()),
            ("/new", "") => report(agent.fresh()),
            ("/resume", which) => report(agent.resume(which)),
            ("/model", which) => report(agent.model(which, &config, &provider::real_env)),
            ("$", command) => agent.shell(command),
            _ => report(agent.user(&text).map(drop)),
        }
    }
}

/// What the person typed, as a command and what follows it: `/resume 2` is `/resume` and `2`,
/// and `$ ls -l` is `$` and `ls -l`. Anything else is a message for the model, also a word
/// that only starts like a command (`/newer`), or a command with words it does not take.
fn command(line: &str) -> (&str, &str) {
    let line = line.trim();
    if let Some(typed) = line.strip_prefix('$') {
        return ("$", typed.trim());
    }
    let (word, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
    (word, rest.trim())
}

fn report(r: Result<(), String>) {
    if let Err(e) = r {
        eprintln!("\x1b[31m[error: {}]\x1b[0m", console::clean(&e));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_line_is_read_strictly() {
        let parse = |line: &str| parse(&line.split_whitespace().map(String::from).collect::<Vec<_>>());
        assert_eq!(parse("").unwrap(), Args::default());
        let sub = parse("--session sub1.jsonl --task go --safe --new").unwrap();
        assert_eq!((sub.session.as_deref(), sub.task.as_deref(), sub.safe, sub.new), (Some("sub1.jsonl"), Some("go"), true, true));
        // What follows a flag that takes a value is its value, whatever it looks like.
        assert_eq!(parse("--task --new").unwrap(), Args { task: Some("--new".into()), ..Default::default() });
        assert!(parse("--sesion sub1.jsonl").is_err_and(|e| e.contains("unknown argument --sesion")));
        assert!(parse("stray").is_err() && parse("--provider").is_err_and(|e| e.contains("needs a value")));
    }

    #[test]
    fn a_command_takes_its_argument() {
        assert_eq!(command("  /resume   2 "), ("/resume", "2"));
        assert_eq!(command("/resume"), ("/resume", ""));
        assert_eq!(command("/model qwen3:8b"), ("/model", "qwen3:8b"));
        assert_eq!(command("/yolo off"), ("/yolo", "off"));
        assert_eq!(command("$ls -l"), ("$", "ls -l"));
        assert_eq!(command(" $ "), ("$", ""));
        assert_eq!(command("   "), ("", ""));
        // A word that only starts like a command is not that command.
        assert_eq!(command("/resumes 2").0, "/resumes");
        assert_eq!(command("fix /new in main.rs"), ("fix", "/new in main.rs"));
    }
}
