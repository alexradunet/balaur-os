//! The console: the terminal balaur runs on. Everything here is about who may use that terminal
//! and what may be drawn on it:
//!   - reading what the person types, and queueing what is typed while balaur works, so that a
//!     message written during an answer can be steered to the model once the operation running
//!     now is over (and parking what was typed before a question appeared, so it can't answer it);
//!   - making text from the model or from a command safe to print;
//!   - lending the terminal to a command while it runs (job control), the way a shell does.

use nix::poll::{poll, PollFd, PollFlags, PollTimeout};
use nix::sys::signal::{killpg, SigSet, Signal};
use nix::sys::termios::{self, LocalFlags, SetArg, SpecialCharacterIndices, Termios};
use nix::unistd::{getpgrp, tcgetpgrp, tcsetpgrp, Pid};
use std::fs::File;
use std::io::{self, BufRead, IsTerminal, Read};
use std::os::fd::AsFd;
use std::collections::VecDeque;
use std::sync::{Condvar, Mutex};
use std::thread;

/// Text from the model or from a command, made safe to print. Control characters can move the
/// cursor, recolour text or rewrite a line already on the screen, such as the command the
/// person is asked to approve. Each becomes `?`; newline and tab stay, a carriage return goes.
pub fn clean(text: &str) -> String {
    text.chars().filter(|c| *c != '\r').map(|c| if c.is_control() && c != '\n' && c != '\t' { '?' } else { c }).collect()
}

/// What a renderer printed, made safe to print as it arrives in pieces. It is `clean` with one
/// thing let through: the escape codes that set a style (bold, dim, italic, underline, reverse)
/// or one of the 16 colours. A renderer can so colour what it adds to the screen, and nothing it
/// prints can move the cursor, clear a line or redraw what is already there. A piece may end
/// inside a character or inside an escape code: the rest is waited for.
#[derive(Default)]
pub struct Styled {
    /// The bytes of a character cut by the end of a piece.
    cut: Vec<u8>,
    /// What followed an ESC so far: nothing yet, or `[` and the numbers of a style code.
    code: Option<String>,
}

impl Styled {
    pub fn feed(&mut self, piece: &[u8]) -> String {
        let mut bytes = std::mem::take(&mut self.cut);
        bytes.extend_from_slice(piece);
        let (mut out, mut rest) = (String::new(), &bytes[..]);
        while !rest.is_empty() {
            match std::str::from_utf8(rest) {
                Ok(text) => {
                    text.chars().for_each(|c| self.put(c, &mut out));
                    break;
                }
                Err(e) => {
                    let (good, bad) = rest.split_at(e.valid_up_to());
                    String::from_utf8_lossy(good).chars().for_each(|c| self.put(c, &mut out));
                    match e.error_len() {
                        // Bytes that are no character at all.
                        Some(n) => {
                            self.put('\u{0}', &mut out);
                            rest = &bad[n..];
                        }
                        None => {
                            self.cut = bad.to_vec();
                            break;
                        }
                    }
                }
            }
        }
        out
    }

    /// The end of the renderer's output: what was still waited for is shown as it is.
    pub fn end(&mut self) -> String {
        let mut out = String::new();
        if !std::mem::take(&mut self.cut).is_empty() {
            out.push('?');
        }
        if let Some(code) = self.code.take() {
            out.push('?');
            out.push_str(&code);
        }
        out
    }

    fn put(&mut self, c: char, out: &mut String) {
        let Some(mut code) = self.code.take() else {
            match c {
                '\x1b' => self.code = Some(String::new()),
                '\r' => {}
                c if c.is_control() && c != '\n' && c != '\t' => out.push('?'),
                c => out.push(c),
            }
            return;
        };
        let numbers = !code.is_empty() && code.len() < 32;
        if (code.is_empty() && c == '[') || (numbers && (c.is_ascii_digit() || c == ';')) {
            code.push(c);
            self.code = Some(code);
        } else if numbers && c == 'm' && code[1..].split(';').all(is_style) {
            out.push('\x1b');
            out.push_str(&code);
            out.push('m');
        } else {
            // Not a style: shown as `clean` shows it, the ESC as `?` and the rest as text.
            out.push('?');
            out.push_str(&code);
            self.put(c, out);
        }
    }
}

/// One number of a style code (`ESC [ 1 ; 36 m`): reset, bold, dim, italic, underline, reverse,
/// their ends, and the 16 colours for text and background. Not blink, not hidden text, and not
/// the 256-colour and truecolour codes, which the kernel console rounds to the 16 anyway.
fn is_style(number: &str) -> bool {
    number.is_empty()
        || number
            .parse::<u8>()
            .is_ok_and(|n| matches!(n, 0..=4 | 7 | 22..=24 | 27 | 30..=37 | 39 | 40..=47 | 49 | 90..=97 | 100..=107))
}

/// Splits what the person typed into lines, keeping a partial line until the rest of it arrives.
struct Lines {
    buf: Vec<u8>,
}

impl Lines {
    fn new() -> Lines {
        Lines { buf: Vec::new() }
    }

    /// The whole lines in `bytes`; the tail without a newline stays.
    fn feed(&mut self, bytes: &[u8]) -> Vec<String> {
        self.buf.extend_from_slice(bytes);
        let mut lines = Vec::new();
        while let Some(end) = self.buf.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = self.buf.drain(..=end).collect();
            lines.push(String::from_utf8_lossy(&line[..line.len() - 1]).trim().to_string());
        }
        lines
    }

    /// The partial line still held, which the end of the input ends; it is held no more.
    fn flush(&mut self) -> Option<String> {
        let rest = std::mem::take(&mut self.buf);
        (!rest.is_empty()).then(|| String::from_utf8_lossy(&rest).trim().to_string())
    }
}

/// One thing the person typed that balaur has not used yet.
#[derive(Debug, PartialEq)]
enum Key {
    Line(String),
    /// Ctrl+D on an empty line: the end of the input, for the one read that meets it, as a
    /// terminal gives it. The read after it waits for the person again.
    End,
}

/// What the person typed and balaur has not used yet, in order: the lines typed ahead of the
/// prompt or of a question, and the ones typed while balaur worked, which steer the model.
struct Typed {
    keys: VecDeque<Key>,
    /// How many keys at the front were typed before the question now asked: they can't answer it.
    parked: usize,
    lines: Lines,
    /// The terminal, read directly (not through std's buffer, which `poll` can't see into).
    /// None in the tests, which feed the keys themselves.
    input: Option<File>,
    /// The terminal is lent to a command, or read for a secret: its keys are not ours to read.
    lent: bool,
    /// The terminal is gone (hung up, or reading it failed): nothing more will come.
    gone: bool,
}

impl Typed {
    fn new(input: Option<File>) -> Typed {
        Typed { keys: VecDeque::new(), parked: 0, lines: Lines::new(), input, lent: false, gone: false }
    }

    /// Bytes read from the terminal: the whole lines in them are queued.
    fn feed(&mut self, bytes: &[u8]) {
        let lines = self.lines.feed(bytes);
        self.keys.extend(lines.into_iter().map(Key::Line));
    }

    /// A read met the end of the input (Ctrl+D). A partial line ends there, as a line, the way
    /// a read up to the newline gave it; on an empty line it is the end. Two ends in a row are
    /// one: the second could only end the same read.
    fn end(&mut self) {
        match self.lines.flush() {
            Some(line) => self.keys.push_back(Key::Line(line)),
            None if self.keys.back() != Some(&Key::End) => self.keys.push_back(Key::End),
            None => {}
        }
    }

    /// The keys typed so far go behind the question about to be asked, so that none of them
    /// answers it unseen. An end of input among them is dropped: it was not meant for it.
    fn park(&mut self) {
        self.keys.retain(|k| *k != Key::End);
        self.parked = self.keys.len();
    }

    /// The answer to the question: the first key typed after it. None while there is none yet;
    /// Some(None) for the end of the input, which is a no.
    fn answer(&mut self) -> Option<Option<String>> {
        Some(match self.keys.remove(self.parked)? {
            Key::Line(line) => Some(line),
            Key::End => None,
        })
    }

    /// The next line for the prompt, parked ones first, since they were typed first. None while
    /// there is none yet; Some(None) for the end of the input.
    fn next(&mut self) -> Option<Option<String>> {
        self.parked = 0;
        Some(match self.keys.pop_front()? {
            Key::Line(line) => Some(line),
            Key::End => None,
        })
    }

    /// The lines typed while balaur worked, to steer the model with: those at the front, up to
    /// the first one that is for the prompt (`for_the_prompt`) or the end of the input. What was
    /// typed after such a line waits for the prompt with it, in order.
    fn steering(&mut self) -> Vec<String> {
        let mut lines = Vec::new();
        while let Some(Key::Line(line)) = self.keys.front() {
            if for_the_prompt(line) {
                break;
            }
            if let Some(Key::Line(line)) = self.keys.pop_front() {
                lines.push(line);
            }
        }
        self.parked = self.parked.saturating_sub(lines.len());
        lines
    }

    /// Reads what the terminal holds now, without waiting, unless its keys are lent. Called
    /// with the lock held, so that no loan begins between the look and the read: a read from
    /// the background would fail, or take a key that is the command's. In line mode the
    /// terminal is ready only with a whole line or Ctrl+D, so the read returns at once. Says
    /// whether it read anything.
    fn pump(&mut self) -> bool {
        if self.lent || self.gone {
            return false;
        }
        let Some(input) = &self.input else { return false };
        let mut fds = [PollFd::new(input.as_fd(), PollFlags::POLLIN)];
        let ready = match poll(&mut fds, PollTimeout::ZERO) {
            Ok(n) => n > 0,
            Err(_) => false,
        };
        if !ready {
            return false;
        }
        let events = fds[0].revents().unwrap_or(PollFlags::empty());
        if events.intersects(PollFlags::POLLERR | PollFlags::POLLNVAL) {
            self.gone = true;
            return false;
        }
        let mut chunk = [0u8; 4096];
        let mut input: &File = input;
        match input.read(&mut chunk) {
            Ok(0) => {
                self.end();
                // Hung up (the SSH connection, the terminal closed): no key will come again.
                self.gone = events.contains(PollFlags::POLLHUP);
            }
            Ok(n) => self.feed(&chunk[..n]),
            Err(e) if e.kind() == io::ErrorKind::Interrupted => return false,
            Err(_) => {
                self.gone = true;
                return false;
            }
        }
        true
    }
}

/// Whether a line typed while balaur worked is for the prompt and not for the model: it starts
/// with `/` or `$`, so it may be a command of balaur's own (`/yolo off`, `/new`, `$ ls`). It
/// runs at the prompt, as typed; a message that only starts that way reaches the model there.
fn for_the_prompt(line: &str) -> bool {
    line.starts_with('/') || line.starts_with('$')
}

/// What was typed and not used yet. Some only while the reader thread runs, on a terminal; on a
/// pipe, read_line reads the input directly and nothing is ever queued.
static TYPED: Mutex<Option<Typed>> = Mutex::new(None);

/// Rung when keys arrive, when a loan ends and when the terminal is gone.
static CHANGED: Condvar = Condvar::new();

/// Says whether the terminal's keys belong to someone else now: a command it is lent to (a
/// password, Ctrl+C), or `read_hidden`. Set before the command is spawned, so that no key goes
/// to the reader in between, and cleared when the loan ends; the reader then takes what the
/// command left unread.
pub fn lend_keys(lent: bool) {
    if let Some(t) = TYPED.lock().unwrap().as_mut() {
        t.lent = lent;
    }
    CHANGED.notify_all();
}

/// Starts the thread that queues what the person types while balaur works, so that a message
/// written during an answer can be sent to the model as steering once the operation running
/// now is over. Only on a terminal: input from a pipe is read at the prompt, as before.
pub fn start_typed_ahead() {
    let stdin = io::stdin();
    if !stdin.is_terminal() || TYPED.lock().unwrap().is_some() {
        return;
    }
    let Ok(input) = stdin.as_fd().try_clone_to_owned() else { return };
    *TYPED.lock().unwrap() = Some(Typed::new(Some(File::from(input))));
    thread::spawn(|| loop {
        // While the keys are lent, wait for the loan to end without looking at the terminal.
        {
            let mut typed = TYPED.lock().unwrap();
            loop {
                match typed.as_ref() {
                    Some(t) if t.gone => return,
                    Some(t) if t.lent => typed = CHANGED.wait(typed).unwrap(),
                    _ => break,
                }
            }
        }
        // Wait for a key without the lock, then read it with the lock held. An interrupted
        // wait only looks again.
        let stdin = io::stdin();
        let mut fds = [PollFd::new(stdin.as_fd(), PollFlags::POLLIN)];
        if poll(&mut fds, PollTimeout::NONE).is_err() {
            continue;
        }
        if let Some(t) = TYPED.lock().unwrap().as_mut() {
            t.pump();
        }
        CHANGED.notify_all();
    });
}

/// Waits on the queue until `take` gives a key or the terminal is gone.
fn wait_for(take: fn(&mut Typed) -> Option<Option<String>>) -> Option<String> {
    let mut typed = TYPED.lock().unwrap();
    loop {
        let t = typed.as_mut()?;
        if let Some(key) = take(t) {
            return key;
        }
        if t.gone {
            return None;
        }
        typed = CHANGED.wait(typed).unwrap();
    }
}

/// One line the person typed, trimmed. None when the input has ended (Ctrl+D). With the reader
/// running, the line comes from its queue, so what was typed ahead of the prompt is read too; on
/// a pipe, the input is read directly. Bytes that are not UTF-8 are replaced, never fatal.
pub fn read_line() -> Option<String> {
    if TYPED.lock().unwrap().is_some() {
        return wait_for(Typed::next);
    }
    let mut bytes = Vec::new();
    match io::stdin().lock().read_until(b'\n', &mut bytes) {
        Ok(n) if n > 0 => Some(String::from_utf8_lossy(&bytes).trim().to_string()),
        _ => None,
    }
}

/// The answer to a question asked after `park_typed_ahead`: the first line typed since. None
/// when the input ended (Ctrl+D), which is a no; the next read waits for the person again.
pub fn read_answer() -> Option<String> {
    if TYPED.lock().unwrap().is_some() {
        return wait_for(Typed::answer);
    }
    read_line()
}

/// Parks what was typed before now, so that keys pressed ahead of a question, or lines pasted
/// after a prompt, can't answer it unseen; they are steered instead (take_steering), or wait
/// for the prompt. Only a terminal has such a queue; input from a pipe or a file is left alone.
pub fn park_typed_ahead() {
    if let Some(t) = TYPED.lock().unwrap().as_mut() {
        t.park();
    }
}

/// What the person typed while balaur was working, to be sent to the model after the operation
/// running now, as steering. What the last command left unread in the terminal is read first:
/// its loan has just ended, and the reader may not have looked yet. A line for the prompt, and
/// what follows it, stay queued for the prompt.
pub fn take_steering() -> Vec<String> {
    match TYPED.lock().unwrap().as_mut() {
        Some(t) => {
            while t.pump() {}
            t.steering()
        }
        None => Vec::new(),
    }
}

/// `read_line` with the terminal's echo off, for a secret. None when the person pressed Ctrl+C
/// or the input ended. While it reads, Ctrl+C is an ordinary key that ends the line (not a
/// signal that would kill balaur with the echo still off), so the terminal is always restored.
pub fn read_hidden() -> Option<String> {
    // The keys are the secret's: the typed-ahead reader must not take them, or the secret could
    // reach the model as steering.
    lend_keys(true);
    let secret = read_hidden_here();
    lend_keys(false);
    secret
}

fn read_hidden_here() -> Option<String> {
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
/// foreground itself; the command then runs as before, without one. The caller sets `lend_keys`
/// before spawning the command; this and the end of the loan clear it, so the typed-ahead reader
/// never takes a key that belongs to the command.
pub fn lend(group: u32) -> Option<Lent> {
    let lent = lend_inner(group);
    // The caller set lend_keys before spawning; a loan that never began gives the keys back.
    if lent.is_none() {
        lend_keys(false);
    }
    lent
}

fn lend_inner(group: u32) -> Option<Lent> {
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
        // The loan is over, and the settings are balaur's again (a line ends with a newline):
        // the typed-ahead reader may take what the command left unread.
        lend_keys(false);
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

    #[test]
    fn a_renderer_can_colour_and_nothing_else() {
        let styled = |text: &str| {
            let mut s = Styled::default();
            s.feed(text.as_bytes()) + &s.end()
        };
        // Styles and the 16 colours pass, alone or joined.
        for code in ["\u{1b}[0m", "\u{1b}[m", "\u{1b}[1;36m", "\u{1b}[2m", "\u{1b}[22;39m", "\u{1b}[97;44m"] {
            assert_eq!(styled(code), code);
        }
        // Everything else is what `clean` makes of it: erase a line, move the cursor, a window
        // title, hidden text, blink, 256 colours, a code that never ends.
        for code in ["\u{1b}[2K\rrm -rf /", "\u{1b}[5A", "\u{1b}]0;title\u{7}", "\u{1b}[8m", "\u{1b}[5m", "\u{1b}[38;5;196m", "\u{1b}[1;", "\u{1b}"] {
            assert_eq!(styled(code), clean(code), "{code:?}");
        }
        assert_eq!(styled("a\tb\nc\r\n"), "a\tb\nc\n");
        assert_eq!(styled("\u{1b}\u{1b}[1mx"), "?\u{1b}[1mx");
    }

    #[test]
    fn styled_text_may_arrive_cut_anywhere() {
        let text = "ș \u{1b}[1;36mtitlu\u{1b}[0m \u{1b}[2K é";
        let whole = {
            let mut s = Styled::default();
            s.feed(text.as_bytes()) + &s.end()
        };
        assert_eq!(whole, "ș \u{1b}[1;36mtitlu\u{1b}[0m ?[2K é");
        for at in 0..text.len() {
            let mut s = Styled::default();
            let cut = s.feed(&text.as_bytes()[..at]) + &s.feed(&text.as_bytes()[at..]) + &s.end();
            assert_eq!(cut, whole, "cut at byte {at}");
        }
        // Bytes that are no character, and a character that never ends.
        let mut s = Styled::default();
        assert_eq!(s.feed(b"a\xffb\xc8") + &s.end(), "a?b?");
    }

    #[test]
    fn typed_input_is_split_into_lines_and_the_partial_kept() {
        let mut lines = Lines::new();
        assert!(lines.feed(b"hel").is_empty());
        assert_eq!(lines.feed(b"lo\nwor"), vec!["hello"]);
        assert_eq!(lines.feed(b"ld\n"), vec!["world"]);
        assert_eq!(lines.flush(), None);
        // Not UTF-8 is replaced, and the line is trimmed.
        let mut lines = Lines::new();
        assert_eq!(lines.feed(b"  caf\xc3\xa9 \n"), vec!["café"]);
        // The end of the input flushes what was held.
        let mut lines = Lines::new();
        assert!(lines.feed(b"tail").is_empty());
        assert_eq!(lines.flush().as_deref(), Some("tail"));
    }

    #[test]
    fn keys_typed_before_a_question_cannot_answer_it_and_steer_the_model_instead() {
        let mut t = Typed::new(None);
        t.feed(b"typed before the question\n");
        t.park();
        assert_eq!(t.answer(), None, "nothing typed since the question");
        t.feed(b"y\nand while it ran\n");
        assert_eq!(t.answer(), Some(Some("y".into())));
        assert_eq!(t.steering(), vec!["typed before the question", "and while it ran"]);
        assert!(t.steering().is_empty(), "taken once, gone");
        assert_eq!(t.next(), None);
    }

    #[test]
    fn a_line_for_the_prompt_and_what_follows_it_wait_for_the_prompt() {
        let mut t = Typed::new(None);
        t.feed(b"use rust\n/yolo off\nthen go on\n$ ls\n");
        assert_eq!(t.steering(), vec!["use rust"]);
        assert!(t.steering().is_empty());
        let mut prompt = Vec::new();
        while let Some(Some(line)) = t.next() {
            prompt.push(line);
        }
        assert_eq!(prompt, ["/yolo off", "then go on", "$ ls"], "in the order typed");
    }

    #[test]
    fn parked_lines_that_were_not_steered_reach_the_prompt_first() {
        let mut t = Typed::new(None);
        t.feed(b"first\n");
        t.park();
        t.feed(b"n\nsecond\n");
        assert_eq!(t.answer(), Some(Some("n".into())));
        // The turn ended before the steering was taken: the prompt gets both, in order.
        assert_eq!(t.next(), Some(Some("first".into())));
        assert_eq!(t.next(), Some(Some("second".into())));
    }

    #[test]
    fn ctrl_d_ends_one_read_and_the_next_one_waits_again() {
        let mut t = Typed::new(None);
        t.feed(b"x\n");
        t.park();
        // Ctrl+D at the question is a no, and the reading goes on.
        t.end();
        assert_eq!(t.answer(), Some(None));
        t.feed(b"hello\n");
        assert_eq!(t.steering(), vec!["x", "hello"]);
        // A Ctrl+D typed before a question does not answer it.
        t.end();
        t.park();
        assert_eq!(t.answer(), None);
        // At the prompt it is the end of the input; two in a row end one read.
        t.end();
        t.end();
        assert_eq!(t.next(), Some(None));
        assert_eq!(t.next(), None);
        // A partial line before Ctrl+D is a line, as a read up to the newline gives it.
        t.feed(b"half");
        t.end();
        assert_eq!(t.next(), Some(Some("half".into())));
        assert_eq!(t.next(), None);
        // Steering stops at the end of the input: what follows is the prompt's.
        t.feed(b"a\n");
        t.end();
        t.feed(b"b\n");
        assert_eq!(t.steering(), vec!["a"]);
        assert_eq!(t.next(), Some(None));
    }

    #[test]
    fn the_terminal_is_read_only_while_its_keys_are_not_lent() {
        let mut child = std::process::Command::new("printf")
            .arg("left by the command\nsecond\n")
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let out = std::os::fd::OwnedFd::from(child.stdout.take().unwrap());
        child.wait().unwrap();
        let mut t = Typed::new(Some(File::from(out)));
        t.lent = true;
        assert!(!t.pump(), "lent: not read");
        assert!(t.keys.is_empty());
        t.lent = false;
        while t.pump() {}
        assert_eq!(t.steering(), vec!["left by the command", "second"]);
        // The writer is gone: so is the input, after what it wrote.
        assert!(t.gone);
        assert_eq!(t.next(), Some(None));
    }
}
