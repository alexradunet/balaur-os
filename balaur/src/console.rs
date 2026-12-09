//! The console: the terminal balaur runs on. Everything here is about who may use that terminal
//! and what may be drawn on it:
//!   - reading what the person types, and dropping what was typed before a question appeared;
//!   - making text from the model or from a command safe to print;
//!   - lending the terminal to a command while it runs (job control), the way a shell does.

use nix::sys::signal::{killpg, SigSet, Signal};
use nix::sys::termios::{self, FlushArg, LocalFlags, SetArg, SpecialCharacterIndices, Termios};
use nix::unistd::{getpgrp, tcgetpgrp, tcsetpgrp, Pid};
use std::fs::File;
use std::io::{self, BufRead, IsTerminal};

/// Text from the model or from a command, made safe to print. Control characters can move the
/// cursor, recolour text or rewrite a line already on the screen, such as the command the
/// person is asked to approve. Each becomes `?`; newline and tab stay, a carriage return goes.
pub fn clean(text: &str) -> String {
    text.chars().filter(|c| *c != '\r').map(|c| if c.is_control() && c != '\n' && c != '\t' { '?' } else { c }).collect()
}

/// One line the person typed, trimmed. None when the input has ended (Ctrl+D). Bytes that are
/// not UTF-8 are replaced, never fatal.
pub fn read_line() -> Option<String> {
    let mut bytes = Vec::new();
    match io::stdin().lock().read_until(b'\n', &mut bytes) {
        Ok(n) if n > 0 => Some(String::from_utf8_lossy(&bytes).trim().to_string()),
        _ => None,
    }
}

/// Throws away what was typed before now, so that keys pressed ahead of a question, or lines
/// pasted after a prompt, can't answer it unseen. Only a terminal has such a queue; input from
/// a pipe or a file is left alone.
pub fn drop_typed_ahead() {
    let stdin = io::stdin();
    if stdin.is_terminal() {
        let _ = termios::tcflush(&stdin, FlushArg::TCIFLUSH);
    }
}

/// `read_line` with the terminal's echo off, for a secret. None when the person pressed Ctrl+C
/// or the input ended. While it reads, Ctrl+C is an ordinary key that ends the line (not a
/// signal that would kill balaur with the echo still off), so the terminal is always restored.
pub fn read_hidden() -> Option<String> {
    let stdin = io::stdin();
    let saved = termios::tcgetattr(&stdin).ok(); // None when the input is not a terminal
    if let Some(mut quiet) = saved.clone() {
        quiet.local_flags.remove(LocalFlags::ECHO | LocalFlags::ISIG);
        quiet.control_chars[SpecialCharacterIndices::VEOL as usize] = 3; // Ctrl+C
        let _ = termios::tcsetattr(&stdin, SetArg::TCSAFLUSH, &quiet);
    }
    // Not `read_line`: that waits for a newline, and Ctrl+C now ends the line without one.
    let mut input = stdin.lock();
    let mut bytes = Vec::new();
    while let Ok(buffer) = input.fill_buf() {
        let end = buffer.iter().position(|b| *b == b'\n' || *b == 3).map(|i| i + 1);
        let take = end.unwrap_or(buffer.len());
        bytes.extend_from_slice(&buffer[..take]);
        input.consume(take);
        if end.is_some() || take == 0 {
            break;
        }
    }
    if let Some(saved) = &saved {
        let _ = termios::tcsetattr(&stdin, SetArg::TCSADRAIN, saved);
        println!();
    }
    let cancelled = bytes.is_empty() || bytes.contains(&3);
    (!cancelled).then(|| String::from_utf8_lossy(&bytes).trim().to_string())
}

/// The terminal on loan to a command; it comes back, with its settings, when this is dropped.
pub struct Lent {
    tty: File,
    ours: Pid,
    settings: Option<Termios>,
}

/// Makes the process group `group` the terminal's foreground group while its command runs, as a
/// shell does for each job. Only the foreground group may read the keyboard or change the
/// terminal's settings (the kernel stops a background group that tries), and Ctrl+C goes to the
/// foreground group alone. So this is what lets `doas` ask for the password, and what makes
/// Ctrl+C stop the command and not balaur. None when balaur has no terminal or is not in the
/// foreground itself; the command then runs as before, without one.
pub fn lend(group: u32) -> Option<Lent> {
    let tty = File::open("/dev/tty").ok()?;
    let ours = getpgrp();
    if tcgetpgrp(&tty).ok()? != ours {
        return None;
    }
    // Taking the terminal back happens from the background, which the kernel answers with
    // SIGTTOU (stop) unless the caller blocks that signal. A child starts with nothing blocked.
    let mut blocked = SigSet::empty();
    blocked.add(Signal::SIGTTOU);
    blocked.thread_block().ok()?;
    let settings = termios::tcgetattr(&tty).ok();
    let group = Pid::from_raw(i32::try_from(group).ok()?);
    tcsetpgrp(&tty, group).ok()?;
    // A command that touched the terminal before this line was stopped: let it go on.
    let _ = killpg(group, Signal::SIGCONT);
    Some(Lent { tty, ours, settings })
}

impl Drop for Lent {
    fn drop(&mut self) {
        let _ = tcsetpgrp(&self.tty, self.ours);
        // A command killed at a password prompt leaves the echo off: put the settings back.
        if let Some(settings) = &self.settings {
            let _ = termios::tcsetattr(&self.tty, SetArg::TCSADRAIN, settings);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_characters_cannot_redraw_the_screen() {
        // An escape sequence that would erase the line and write another command over it.
        assert_eq!(clean("ls\u{1b}[2K\rrm -rf /"), "ls?[2Krm -rf /");
        assert_eq!(clean("a\tb\nc\r\n"), "a\tb\nc\n");
        assert_eq!(clean("caf\u{e9} \u{9b}31m"), "caf\u{e9} ?31m");
    }
}
