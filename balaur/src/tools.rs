//! The one built-in tool, `sh`, and the process runner it shares with extensions and hooks.
//! Every command runs as its own short-lived process in its own process group, so a timeout
//! kills the command and everything it started. There is no shell kept between calls.
//! A command the person types (`$`) gets the terminal itself: `run_on_terminal`.

use crate::console;
use nix::sys::signal::{killpg, Signal};
use nix::sys::wait::{waitpid, WaitPidFlag, WaitStatus};
use nix::unistd::Pid;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

/// How many characters of a result the model gets: the end of the output, where errors are.
pub const MAX_OUTPUT: usize = 30_000;

/// How many bytes of each output stream are held while a command runs. A command may print
/// without end (`yes`); only the end is ever used, so only the end is kept. Four bytes is the
/// longest a character gets, so this always covers MAX_OUTPUT characters.
const KEEP: usize = MAX_OUTPUT * 4;

/// The environment variables that hold API keys: every one a provider profile names
/// (`key_env`), not only the profile in use, since /model changes it. Commands don't inherit
/// them. A key is still not secret from the agent, which runs as the same user and can read
/// the same files; this only keeps it out of `env` and of logs.
static HIDDEN_ENV: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Keeps the variable `name` out of every command started from now on.
pub fn hide_env(name: &str) {
    let mut hidden = HIDDEN_ENV.lock().unwrap_or_else(|e| e.into_inner());
    if !hidden.iter().any(|n| n == name) {
        hidden.push(name.to_string());
    }
}

/// Takes the key variables out of the environment `cmd` starts with.
pub fn without_keys(cmd: &mut Command) {
    for key in HIDDEN_ENV.lock().unwrap_or_else(|e| e.into_inner()).iter() {
        cmd.env_remove(key);
    }
}

pub fn sh_definition() -> Value {
    json!({
        "name": "sh",
        "description": "Run one command line in a fresh bash shell on Balaur OS (Alpine Linux, \
            BusyBox, apk, doas). Use it for everything: reading and writing files, building, \
            testing, inspecting the system. Each call starts a new shell in the session's \
            working folder: cd, export and shell variables do NOT carry over to the next call, \
            so chain them (`cd src && cargo build`) or use absolute paths. Returns stdout, then \
            stderr, then the exit code; long output keeps only its last 30000 characters. \
            Commands are killed after `timeout` seconds (default 120, at most 1800). Standard \
            input is empty. A command that asks on the terminal itself is answered by the \
            person: doas asks them for their password, and they can stop a command with Ctrl+C.",
        "parameters": {
            "type": "object",
            "properties": {
                "command": {"type": "string", "description": "The command line, run with bash -c."},
                "timeout": {"type": "integer", "description": "Seconds before it is killed (default 120, max 1800)."}
            },
            "required": ["command"]
        }
    })
}

/// How a command ended.
pub enum End {
    Exit(i32),
    /// Killed by this signal: 2 is Ctrl+C from the person.
    Signal(i32),
    TimedOut,
    NotStarted,
}

impl End {
    /// How it ended, for the reader of its output; empty when it ended well. `secs` is the
    /// timeout that applied.
    pub fn note(&self, secs: u64) -> String {
        match self {
            End::Exit(0) | End::NotStarted => String::new(),
            End::Exit(c) => format!("[exit {c}]"),
            End::Signal(2) => "[stopped by the person with Ctrl+C]".into(),
            End::Signal(s) => format!("[killed by signal {s}]"),
            End::TimedOut => format!("[killed after {secs}s]"),
        }
    }
}

pub struct Outcome {
    pub stdout: String,
    pub stderr: String,
    pub end: End,
    /// Bytes of output that were let go while the command ran (see KEEP).
    pub dropped: usize,
}

impl Outcome {
    /// The text for the tool message, and whether it is an error. `secs` is the timeout that
    /// applied. A tool that succeeded may keep its stderr to itself (`stderr_always` false).
    pub fn report(self, secs: u64, stderr_always: bool) -> (String, bool) {
        let ok = matches!(self.end, End::Exit(0));
        let mut text = self.stdout;
        if (stderr_always || !ok) && !self.stderr.is_empty() {
            if !text.is_empty() && !text.ends_with('\n') {
                text.push('\n');
            }
            text.push_str(&self.stderr);
        }
        let how = self.end.note(secs);
        if !how.is_empty() {
            if !text.is_empty() && !text.ends_with('\n') {
                text.push('\n');
            }
            text.push_str(&how);
        }
        (tail(&text, MAX_OUTPUT, self.dropped), !ok)
    }
}

/// Runs `cmd` with `input` on stdin, capturing the end of stdout and stderr, and kills its
/// whole process group after `timeout`. The terminal is the command's while it runs.
pub fn run(mut cmd: Command, input: &str, timeout: Duration) -> Outcome {
    without_keys(&mut cmd);
    cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).process_group(0);
    // The keys are the command's from here on: the typed-ahead reader must not take them.
    console::lend_keys(true);
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            console::lend_keys(false);
            return Outcome { stdout: String::new(), stderr: format!("could not start: {e}"), end: End::NotStarted, dropped: 0 }
        }
    };
    let _terminal = console::lend(child.id());
    if let Some(mut stdin) = child.stdin.take() {
        let text = input.to_string();
        thread::spawn(move || {
            let _ = stdin.write_all(text.as_bytes());
        });
    }
    // Drain both pipes on their own threads, so a chatty process can't block on a full pipe.
    let (tx, rx) = mpsc::channel::<(usize, (String, usize))>();
    let pipes: [Option<Box<dyn Read + Send>>; 2] =
        [child.stdout.take().map(|p| Box::new(p) as _), child.stderr.take().map(|p| Box::new(p) as _)];
    for (n, pipe) in pipes.into_iter().enumerate() {
        let tx = tx.clone();
        thread::spawn(move || {
            let _ = tx.send((n, pipe.map(read_tail).unwrap_or_default()));
        });
    }
    drop(tx);

    let group = Pid::from_raw(child.id() as i32);
    let kill_group = || {
        let _ = killpg(group, Signal::SIGKILL);
    };
    let exited = |status: std::process::ExitStatus| match status.code() {
        Some(code) => End::Exit(code),
        None => End::Signal(status.signal().unwrap_or(0)),
    };
    let deadline = Instant::now() + timeout;
    let mut notes = String::new();
    let end = loop {
        match child.try_wait() {
            Ok(Some(status)) => break exited(status),
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(20)),
            _ => {
                kill_group();
                // A command that became root (through doas) can't be killed by balaur. Don't
                // wait for it forever: say so and go on.
                let gone = (0..100).any(|_| {
                    thread::sleep(Duration::from_millis(20));
                    matches!(child.try_wait(), Ok(Some(_)))
                });
                if !gone {
                    notes.push_str("\n[it could not be killed (it runs as root?) and is still running]");
                }
                break End::TimedOut;
            }
        }
    };
    // Something the command started in the background can keep the pipes open after the
    // command itself has exited. Give it two seconds, then stop the leftovers.
    let mut texts = [String::new(), String::new()];
    let (mut leftovers, mut dropped) = (false, 0);
    for _ in 0..2 {
        let patience = Duration::from_secs(2);
        let got = rx.recv_timeout(patience).or_else(|e| {
            if e == RecvTimeoutError::Disconnected {
                return Err(e);
            }
            leftovers = true;
            kill_group();
            rx.recv_timeout(patience)
        });
        match got {
            Ok((n, (text, lost))) => {
                texts[n] = text;
                dropped += lost;
            }
            Err(RecvTimeoutError::Timeout) => {
                notes.push_str("\n[a process it started could not be stopped and still holds its output]");
                leftovers = false;
                break;
            }
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    if leftovers {
        notes.push_str("\n[background processes it started were stopped: run long-lived services with nohup and a log file, or as an OpenRC service]");
    }
    let [stdout, mut stderr] = texts;
    stderr.push_str(&notes);
    Outcome { stdout, stderr, end, dropped }
}

/// Reads a pipe to its end, holding only the last KEEP bytes or so. Returns them as text, and
/// how many bytes before them were let go.
fn read_tail(mut pipe: Box<dyn Read + Send>) -> (String, usize) {
    let (mut kept, mut chunk, mut dropped) = (Vec::new(), [0u8; 8192], 0usize);
    while let Ok(n @ 1..) = pipe.read(&mut chunk) {
        kept.extend_from_slice(&chunk[..n]);
        if kept.len() > 2 * KEEP {
            dropped += kept.len() - KEEP;
            kept.drain(..kept.len() - KEEP);
        }
    }
    (String::from_utf8_lossy(&kept).into_owned(), dropped)
}

/// The folder commands run in: the session's working folder (where balaur started), or the
/// home folder once that one is gone (a command can't start in a folder that no longer exists).
pub fn folder(cwd: &Path) -> PathBuf {
    if cwd.is_dir() {
        cwd.to_path_buf()
    } else {
        std::env::var_os("HOME").map(PathBuf::from).filter(|h| h.is_dir()).unwrap_or_else(|| "/".into())
    }
}

/// Runs `cmd` on balaur's own terminal, for a command the person typed. Nothing is piped: its
/// output streams, it reads the keyboard, and a full-screen program works. There is no timeout:
/// the person is there, and Ctrl+C is theirs.
pub fn run_on_terminal(mut cmd: Command) -> End {
    without_keys(&mut cmd);
    cmd.process_group(0);
    // The keys are the command's from here on: the typed-ahead reader must not take them.
    console::lend_keys(true);
    let child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            console::lend_keys(false);
            eprintln!("could not start: {e}");
            return End::NotStarted;
        }
    };
    let _terminal = console::lend(child.id());
    let pid = Pid::from_raw(child.id() as i32);
    loop {
        // Not std's wait: it does not report a stopped child.
        match waitpid(pid, Some(WaitPidFlag::WUNTRACED)) {
            Ok(WaitStatus::Exited(_, code)) => return End::Exit(code),
            Ok(WaitStatus::Signaled(_, signal, _)) => return End::Signal(signal as i32),
            // Ctrl+Z stopped it. balaur keeps no list of stopped jobs to come back to, and a
            // stopped command would hold the terminal for good: it goes on at once.
            Ok(WaitStatus::Stopped(..)) => {
                let _ = killpg(pid, Signal::SIGCONT);
            }
            Ok(_) => {}
            Err(_) => return End::NotStarted,
        }
    }
}

/// `command` as a shell would run it, in `dir`: bash, or BusyBox ash where bash is missing.
pub fn shell_command(command: &str, dir: &Path) -> Command {
    let mut cmd = Command::new(if Path::new("/bin/bash").exists() { "/bin/bash" } else { "/bin/sh" });
    cmd.arg("-c").arg(command).current_dir(dir);
    cmd
}

/// The `sh` tool: returns the text for the tool message and whether it is an error.
pub fn sh(input: &Value, cwd: &Path) -> (String, bool) {
    let Some(command) = input["command"].as_str() else {
        return ("missing \"command\"".into(), true);
    };
    let secs = input["timeout"].as_u64().unwrap_or(120).clamp(1, 1800);
    let dir = folder(cwd);
    let cmd = shell_command(command, &dir);
    let (mut text, is_error) = run(cmd, "", Duration::from_secs(secs)).report(secs, true);
    if dir != cwd {
        text = format!("[the working folder {} no longer exists: this ran in {}]\n{text}", cwd.display(), dir.display());
    }
    (text, is_error)
}

/// Keeps the last `max` characters, saying how much was cut. `earlier` counts what was let go
/// before `text` (bytes, so the total is then approximate).
pub fn tail(text: &str, max: usize, earlier: usize) -> String {
    let n = text.chars().count();
    if n <= max && earlier == 0 {
        return if text.is_empty() { "(no output)".into() } else { text.to_string() };
    }
    let kept: String = text.chars().skip(n.saturating_sub(max)).collect();
    let about = if earlier > 0 { "about " } else { "" };
    format!("[{about}{} characters cut]\n{kept}", n.saturating_sub(max) + earlier)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_reports_exit_codes_and_times_out() {
        let tmp = std::env::temp_dir();
        let (out, err) = sh(&json!({"command": "echo hi; echo oops >&2"}), &tmp);
        assert_eq!(out, "hi\noops\n");
        assert!(!err);
        let (out, err) = sh(&json!({"command": "exit 3"}), &tmp);
        assert!(err && out.ends_with("[exit 3]"));
        // cd does not carry over: each call is a fresh shell.
        let (out, _) = sh(&json!({"command": "pwd"}), &tmp);
        assert_eq!(out.trim(), tmp.to_str().unwrap().trim_end_matches('/'));
        let started = Instant::now();
        let (out, err) = sh(&json!({"command": "sleep 30 & sleep 30", "timeout": 1}), &tmp);
        assert!(err && out.contains("[killed after 1s]"));
        assert!(started.elapsed() < Duration::from_secs(5), "the whole group was killed");
    }

    #[test]
    fn says_how_a_command_ended() {
        let tmp = std::env::temp_dir();
        let (out, err) = sh(&json!({"command": "kill -TERM $$"}), &tmp);
        assert!(err && out.ends_with("[killed by signal 15]"), "{out}");
        let (out, err) = sh(&json!({"command": "kill -INT $$"}), &tmp);
        assert!(err && out.ends_with("[stopped by the person with Ctrl+C]"), "{out}");
        // Standard input is empty: a command that reads it gets nothing and goes on.
        let (out, err) = sh(&json!({"command": "cat; echo after"}), &tmp);
        assert_eq!((out.as_str(), err), ("after\n", false));
    }

    #[test]
    fn endless_output_is_not_held_in_memory() {
        // 4 MB of output: only the end is kept, and the model is told the rest was cut.
        let (out, err) = sh(&json!({"command": "head -c 4000000 /dev/zero | tr '\\0' x; echo END"}), &std::env::temp_dir());
        assert!(!err && out.ends_with("END\n"));
        assert!(out.starts_with("[about 39") && out.contains("characters cut]"), "{}", &out[..60]);
        assert!(out.len() < MAX_OUTPUT + 200);
    }

    #[test]
    fn a_missing_working_folder_falls_back_to_home() {
        let gone = std::env::temp_dir().join(format!("balaur-gone-{}", std::process::id()));
        let (out, err) = sh(&json!({"command": "echo still works"}), &gone);
        assert!(!err && out.contains("no longer exists") && out.ends_with("still works\n"), "{out}");
    }

    #[test]
    fn the_key_variable_is_not_passed_on() {
        // The variable exists only inside this test's command line, so the test needs no
        // change to this process's own environment.
        hide_env("BALAUR_TEST_KEY");
        hide_env("BALAUR_TEST_KEY_TWO");
        let mut cmd = Command::new("/bin/sh");
        cmd.arg("-c").arg("echo \"[${BALAUR_TEST_KEY:-none}] [${BALAUR_TEST_KEY_TWO:-none}] [$BALAUR_TEST_KEPT]\"");
        cmd.env("BALAUR_TEST_KEY", "secret").env("BALAUR_TEST_KEY_TWO", "secret").env("BALAUR_TEST_KEPT", "kept");
        // Every profile's key variable is hidden, not only the first one named.
        assert_eq!(run(cmd, "", Duration::from_secs(5)).stdout, "[none] [none] [kept]\n");
    }

    #[test]
    fn a_command_on_the_terminal_ends_like_any_other_and_cannot_stay_stopped() {
        let on_terminal = |command: &str| run_on_terminal(shell_command(command, &std::env::temp_dir()));
        assert!(matches!(on_terminal("exit 3"), End::Exit(3)));
        assert!(matches!(on_terminal("kill -TERM $$"), End::Signal(15)));
        // What Ctrl+Z does: the command is continued, and ends by itself.
        assert!(matches!(on_terminal("kill -STOP $$; exit 5"), End::Exit(5)));
    }

    #[test]
    fn what_a_command_left_running_is_stopped_and_said() {
        // The command ends at once, but what it started still holds its output.
        let started = Instant::now();
        let (out, err) = sh(&json!({"command": "sleep 30 & echo started"}), &std::env::temp_dir());
        assert!(!err && out.starts_with("started\n") && out.contains("background processes it started were stopped"), "{out}");
        assert!(started.elapsed() < Duration::from_secs(10));
        // With its output sent elsewhere, it is left alone and nothing is waited for.
        let started = Instant::now();
        let (out, _) = sh(&json!({"command": "sleep 2 > /dev/null 2>&1 & echo started"}), &std::env::temp_dir());
        assert!(out == "started\n" && started.elapsed() < Duration::from_secs(1), "{out}");
    }

    #[test]
    fn tail_keeps_the_end() {
        assert_eq!(tail("abcdef", 3, 0), "[3 characters cut]\ndef");
        assert_eq!(tail("", 3, 0), "(no output)");
        assert_eq!(tail("ăîșț", 2, 0), "[2 characters cut]\nșț");
        assert_eq!(tail("abc", 5, 100), "[about 100 characters cut]\nabc");
    }
}
