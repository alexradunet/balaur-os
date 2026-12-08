//! The one built-in tool, `sh`, and the process runner it shares with extensions and hooks.
//! Every command runs as its own short-lived process in its own process group, so a timeout
//! kills the command and everything it started. There is no shell kept between calls.

use serde_json::{json, Value};
use std::io::{Read, Write};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

pub const MAX_OUTPUT: usize = 30_000;

pub fn sh_definition() -> Value {
    json!({
        "name": "sh",
        "description": "Run one command line in a fresh bash shell on Balaur OS (Alpine Linux, \
            BusyBox, apk, doas). Use it for everything: reading and writing files, building, \
            testing, inspecting the system. Each call starts a new shell in the session's \
            working folder: cd, export and shell variables do NOT carry over to the next call, \
            so chain them (`cd src && cargo build`) or use absolute paths. Returns stdout, then \
            stderr, then the exit code; long output keeps only its last 30000 characters. \
            Commands are killed after `timeout` seconds (default 120, at most 1800). Commands \
            using doas let the person type their password on the console.",
        "input_schema": {
            "type": "object",
            "properties": {
                "command": {"type": "string", "description": "The command line, run with bash -c."},
                "timeout": {"type": "integer", "description": "Seconds before it is killed (default 120, max 1800)."}
            },
            "required": ["command"]
        }
    })
}

pub struct Outcome {
    pub stdout: String,
    pub stderr: String,
    /// None when the process was killed (timeout) or could not start.
    pub code: Option<i32>,
    pub timed_out: bool,
}

/// Runs `cmd` with `input` on stdin (or the terminal's stdin when `input` is None), capturing
/// stdout and stderr, and kills its whole process group after `timeout`.
pub fn run(mut cmd: Command, input: Option<&str>, timeout: Duration) -> Outcome {
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped()).process_group(0);
    cmd.stdin(if input.is_some() { Stdio::piped() } else { Stdio::inherit() });
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            return Outcome { stdout: String::new(), stderr: format!("could not start: {e}"), code: None, timed_out: false }
        }
    };
    if let (Some(text), Some(mut stdin)) = (input, child.stdin.take()) {
        let text = text.to_string();
        thread::spawn(move || {
            let _ = stdin.write_all(text.as_bytes());
        });
    }
    // Drain both pipes on their own threads, so a chatty process can't block on a full pipe.
    let (tx, rx) = mpsc::channel::<(usize, String)>();
    for (n, pipe) in [
        child.stdout.take().map(|p| Box::new(p) as Box<dyn Read + Send>),
        child.stderr.take().map(|p| Box::new(p) as Box<dyn Read + Send>),
    ]
    .into_iter()
    .enumerate()
    {
        let tx = tx.clone();
        thread::spawn(move || {
            let mut buf = Vec::new();
            if let Some(mut p) = pipe {
                let _ = p.read_to_end(&mut buf);
            }
            let _ = tx.send((n, String::from_utf8_lossy(&buf).into_owned()));
        });
    }
    drop(tx);

    let pid = rustix::process::Pid::from_child(&child);
    let kill_group = || {
        let _ = rustix::process::kill_process_group(pid, rustix::process::Signal::KILL);
    };
    let deadline = Instant::now() + timeout;
    let mut timed_out = false;
    let code = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status.code(),
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(20)),
            _ => {
                timed_out = true;
                kill_group();
                let _ = child.wait();
                break None;
            }
        }
    };
    // Something the command started in the background can keep the pipes open after the
    // command itself has exited. Give it two seconds, then stop the leftovers.
    let mut texts = [String::new(), String::new()];
    let mut leftovers = false;
    for _ in 0..2 {
        let got = match rx.recv_timeout(Duration::from_secs(2)) {
            Ok(got) => Ok(got),
            Err(mpsc::RecvTimeoutError::Timeout) => {
                leftovers = true;
                kill_group();
                rx.recv().map_err(|_| ())
            }
            Err(_) => Err(()),
        };
        if let Ok((n, text)) = got {
            texts[n] = text;
        }
    }
    let [stdout, mut stderr] = texts;
    if leftovers {
        stderr.push_str("\n[background processes it started were stopped: run long-lived services with nohup and a log file, or as an OpenRC service]");
    }
    Outcome { stdout, stderr, code, timed_out }
}

/// The `sh` tool: returns the text for the tool_result and whether it is an error.
pub fn sh(input: &Value, cwd: &Path) -> (String, bool) {
    let Some(command) = input["command"].as_str() else {
        return ("missing \"command\"".into(), true);
    };
    let secs = input["timeout"].as_u64().unwrap_or(120).clamp(1, 1800);
    let mut cmd = Command::new(if Path::new("/bin/bash").exists() { "/bin/bash" } else { "/bin/sh" });
    cmd.arg("-c").arg(command).current_dir(cwd);
    // doas asks for the password on the terminal: that password is the person's approval.
    // Every other command gets an empty stdin, so nothing can sit waiting for input.
    let stdin = if command.contains("doas") { None } else { Some("") };
    let o = run(cmd, stdin, Duration::from_secs(secs));
    let mut text = o.stdout;
    if !o.stderr.is_empty() {
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(&o.stderr);
    }
    match o.code {
        Some(0) => {}
        Some(c) => text.push_str(&format!("\n[exit {c}]")),
        None if o.timed_out => text.push_str(&format!("\n[killed after {secs}s]")),
        None => text.push_str("\n[killed by a signal]"),
    }
    (tail(&text, MAX_OUTPUT), o.code != Some(0))
}

/// Keeps the last `max` characters, saying how much was cut.
pub fn tail(text: &str, max: usize) -> String {
    let n = text.chars().count();
    if n <= max {
        return if text.is_empty() { "(no output)".into() } else { text.to_string() };
    }
    let kept: String = text.chars().skip(n - max).collect();
    format!("[{} characters cut]\n{kept}", n - max)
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
    fn tail_keeps_the_end() {
        assert_eq!(tail("abcdef", 3), "[3 characters cut]\ndef");
        assert_eq!(tail("", 3), "(no output)");
    }
}
