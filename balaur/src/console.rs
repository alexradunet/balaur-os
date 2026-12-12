//! The console: the terminal balaur runs on. Everything here is about who may use that terminal
//! and what may be drawn on it:
//!   - reading what the person types, and queueing what is typed while balaur works, so that a
//!     message written during an answer can be steered to the model once the operation running
//!     now is over (and parking what was typed before a question appeared, so it can't answer it);
//!   - making text from the model or from a command safe to print;
//!   - lending the terminal to a command while it runs (job control), the way a shell does.

use nix::poll::{poll, PollFd, PollFlags};
use nix::sys::signal::{killpg, SigSet, Signal};
use nix::sys::termios::{self, LocalFlags, SetArg, SpecialCharacterIndices, Termios};
use nix::unistd::{getpgrp, tcgetpgrp, tcsetpgrp, Pid};
use std::fs::File;
use std::io::{self, BufRead, IsTerminal, Read};
use std::os::fd::AsFd;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Mutex};
use std::thread;
use std::time::Duration;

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

    /// The partial line still held, at the end of the input.
    fn flush(&mut self) -> Option<String> {
        (!self.buf.is_empty()).then(|| String::from_utf8_lossy(&self.buf).trim().to_string())
    }
}

/// The lines typed ahead of the prompt, and the ones parked before a question: steering, to send
/// to the model after the operation that is running (take_steering). The receiver is there only
/// when the input is a terminal and the reader thread runs; on a pipe, read_line reads the input
/// directly and nothing is ever parked.
struct TypedAhead {
    rx: mpsc::Receiver<Option<String>>,
    parked: Vec<String>,
}

impl TypedAhead {
    /// The next line, waiting for it; None at the end of the input (Ctrl+D).
    fn read_line(&mut self) -> Option<String> {
        self.rx.recv().ok().flatten()
    }

    /// Moves the lines typed so far out of the queue, so that they cannot answer a question
    /// asked now; they wait to be steered instead.
    fn park(&mut self) {
        while let Ok(Some(line)) = self.rx.try_recv() {
            self.parked.push(line);
        }
    }

    /// The parked lines and the ones queued since: what the person typed while balaur worked.
    fn take(&mut self) -> Vec<String> {
        let mut lines = std::mem::take(&mut self.parked);
        while let Ok(Some(line)) = self.rx.try_recv() {
            lines.push(line);
        }
        lines
    }
}

static TYPED: Mutex<Option<TypedAhead>> = Mutex::new(None);

/// True while the terminal is lent to a command: the keys are the command's then (a password,
/// Ctrl+C), and the reader below must not take them. What the command did not read stays in the
/// terminal's queue and is picked up when the loan ends.
static LENT: AtomicBool = AtomicBool::new(false);

/// Says whether the terminal is lent to a command now. Set before the command is spawned, so that
/// no key goes to the reader in between, and cleared when the loan ends.
pub fn lend_keys(lent: bool) {
    LENT.store(lent, Ordering::SeqCst);
}

/// Starts the thread that queues what the person types while balaur works, so that a message
/// written during an answer can be sent to the model as steering once the operation running
/// now is over. Only on a terminal: input from a pipe is read at the prompt, as before.
pub fn start_typed_ahead() {
    if !io::stdin().is_terminal() || TYPED.lock().unwrap().is_some() {
        return;
    }
    let (tx, rx) = mpsc::channel::<Option<String>>();
    thread::spawn(move || {
        let stdin = io::stdin();
        let mut lines = Lines::new();
        loop {
            // While the terminal is lent, the keys belong to the command: wait without reading.
            if LENT.load(Ordering::SeqCst) {
                thread::sleep(Duration::from_millis(100));
                continue;
            }
            let mut fds = [PollFd::new(stdin.as_fd(), PollFlags::POLLIN)];
            let ready = match poll(&mut fds, 100u16) {
                Ok(n) => n,
                Err(_) => {
                    let _ = tx.send(None);
                    return;
                }
            };
            // Lent again while waiting: leave the keys to the command.
            if ready == 0 || LENT.load(Ordering::SeqCst) {
                continue;
            }
            let mut chunk = [0u8; 512];
            match stdin.lock().read(&mut chunk) {
                // The input ended (Ctrl+D): the line still held goes, then None.
                Ok(0) => {
                    if let Some(line) = lines.flush() {
                        let _ = tx.send(Some(line));
                    }
                    let _ = tx.send(None);
                    return;
                }
                Ok(n) => {
                    for line in lines.feed(&chunk[..n]) {
                        if tx.send(Some(line)).is_err() {
                            return;
                        }
                    }
                }
                Err(_) => {
                    let _ = tx.send(None);
                    return;
                }
            }
        }
    });
    *TYPED.lock().unwrap() = Some(TypedAhead { rx, parked: Vec::new() });
}

/// One line the person typed, trimmed. None when the input has ended (Ctrl+D). With the reader
/// running, the line comes from its queue, so what was typed ahead of the prompt is read too; on
/// a pipe, the input is read directly. Bytes that are not UTF-8 are replaced, never fatal.
pub fn read_line() -> Option<String> {
    let mut typed = TYPED.lock().unwrap();
    match typed.as_mut() {
        Some(t) => t.read_line(),
        None => {
            let mut bytes = Vec::new();
            match io::stdin().lock().read_until(b'\n', &mut bytes) {
                Ok(n) if n > 0 => Some(String::from_utf8_lossy(&bytes).trim().to_string()),
                _ => None,
            }
        }
    }
}

/// Parks what was typed before now, so that keys pressed ahead of a question, or lines pasted
/// after a prompt, can't answer it unseen; they are steered instead (take_steering). Only a
/// terminal has such a queue; input from a pipe or a file is left alone.
pub fn park_typed_ahead() {
    if let Some(t) = TYPED.lock().unwrap().as_mut() {
        t.park();
    }
}

/// What the person typed while balaur was working, parked before a question or queued since:
/// to be sent to the model after the operation running now, as steering.
pub fn take_steering() -> Vec<String> {
    match TYPED.lock().unwrap().as_mut() {
        Some(t) => t.take(),
        None => Vec::new(),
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
        // The loan is over: the typed-ahead reader may take what the command left unread.
        lend_keys(false);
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
    fn parked_lines_cannot_answer_a_question_and_steering_takes_them_all() {
        let (tx, rx) = mpsc::channel();
        let mut t = TypedAhead { rx, parked: Vec::new() };
        tx.send(Some("typed before the question".into())).unwrap();
        t.park();
        // Nothing is left in the queue for a read_line to answer the question with.
        assert!(t.rx.try_recv().is_err());
        tx.send(Some("typed while it worked".into())).unwrap();
        tx.send(Some("and one more".into())).unwrap();
        assert_eq!(t.take(), vec!["typed before the question", "typed while it worked", "and one more"]);
        assert!(t.take().is_empty(), "taken once, gone");
        // The end of the input still reaches read_line after a park.
        tx.send(None).unwrap();
        let (tx, rx) = mpsc::channel();
        let mut t = TypedAhead { rx, parked: Vec::new() };
        tx.send(Some("line".into())).unwrap();
        t.park();
        tx.send(None).unwrap();
        assert_eq!(t.read_line(), None);
    }
}
