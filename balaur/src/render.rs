//! The renderer: an extension's program that draws what the model and its tools produce, in
//! place of the plain drawing in agent.rs. An extension folder with an executable `render` is
//! one; the last one found draws (the person's own come after the shipped ones).
//!
//! The renderer gets events on stdin, one JSON object on each line, and what it prints goes to
//! the screen:
//!   {"type":"thinking","text":"..."}   the model's reasoning, piece by piece as it streams
//!   {"type":"text","text":"..."}       the model's reply, piece by piece as it streams
//!   {"type":"call","name":"sh","text":"..."}                     a tool call that runs unasked
//!   {"type":"result","name":"sh","text":"...","is_error":false}  what a tool returned
//! One reply is one run of the renderer, and so is each call and each result. Its stdin ends
//! when the piece ends; balaur then waits for it to exit before it draws anything else.
//!
//! Two rules keep the screen the person's. The text in an event has its control characters
//! made harmless before the renderer sees it, and the renderer's output passes
//! `console::Styled`: styles and the 16 colours, nothing that moves the cursor. And the
//! renderer never gets the call the person is asked about, the question, or balaur's own
//! notes: balaur draws those itself. A renderer that cannot start, exits with an error or
//! does not end makes its piece be drawn plainly (agent.rs decides that).
//! skills/extensions.md is the contract as an extension's author reads it; keep the two in step.

use crate::console::Styled;
use crate::ext::Ext;
use crate::tools::HIDDEN_ENV;
use nix::sys::signal::{killpg, Signal};
use nix::unistd::Pid;
use serde_json::Value;
use std::io::{Read, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

/// How long a renderer has to exit after its input ended.
pub const PATIENCE: Duration = Duration::from_secs(10);

/// The extension that draws: the last one with a `render`.
pub fn pick(exts: &[Ext]) -> Option<&Ext> {
    exts.iter().rev().find(|e| e.render)
}

/// The folder of a renderer and when a file in it last changed: a renderer that failed is left
/// out until this differs, so a broken one is reported once and a mended one is tried again.
pub fn stamp(dir: &Path) -> (PathBuf, Option<SystemTime>) {
    let files = std::fs::read_dir(dir).into_iter().flatten().flatten();
    let changed = files.filter_map(|f| f.metadata().and_then(|m| m.modified()).ok()).max();
    (dir.to_path_buf(), changed)
}

/// A renderer that is running: events go in, and what it prints goes to `screen`.
pub struct Stream {
    child: Child,
    /// To the thread that writes the renderer's stdin. A renderer that reads slowly, or not at
    /// all, must not hold up the model's stream.
    events: Sender<String>,
    /// From the thread that copies the renderer's output to the screen: the last character it
    /// drew, once the output has ended.
    drawn: Receiver<Option<char>>,
}

impl Stream {
    /// Starts the renderer of the extension in `dir`, in that folder. None when it cannot start.
    pub fn start(dir: &Path, mut screen: Box<dyn Write + Send>) -> Option<Stream> {
        let mut cmd = Command::new(dir.join("render"));
        cmd.current_dir(dir).env("BALAUR_EXT_DIR", dir);
        if let Some(key) = HIDDEN_ENV.get() {
            cmd.env_remove(key);
        }
        // Its own process group, so that it and what it started can be stopped together.
        cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).process_group(0);
        let mut child = cmd.spawn().ok()?;
        let (mut stdin, mut stdout) = (child.stdin.take()?, child.stdout.take()?);

        let (events, lines) = mpsc::channel::<String>();
        thread::spawn(move || {
            for line in lines {
                if stdin.write_all(line.as_bytes()).is_err() {
                    break;
                }
            }
        });
        let (done, drawn) = mpsc::channel();
        thread::spawn(move || {
            let (mut styled, mut chunk, mut last) = (Styled::default(), [0u8; 4096], None);
            let mut draw = |text: String| {
                last = text.chars().last().or(last);
                let _ = screen.write_all(text.as_bytes()).and_then(|_| screen.flush());
            };
            while let Ok(n @ 1..) = stdout.read(&mut chunk) {
                draw(styled.feed(&chunk[..n]));
            }
            draw(styled.end());
            let _ = done.send(last);
        });
        Some(Stream { child, events, drawn })
    }

    pub fn send(&self, event: &Value) {
        let _ = self.events.send(format!("{event}\n"));
    }

    /// Ends the renderer's input and waits for it to exit. Says what it drew last, or None when
    /// it failed: it exited with an error, or had to be stopped after `patience`.
    pub fn finish(self, patience: Duration) -> Option<Option<char>> {
        let Stream { mut child, events, drawn } = self;
        drop(events);
        let group = Pid::from_raw(child.id() as i32);
        let deadline = Instant::now() + patience;
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break Some(status),
                Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(10)),
                _ => break None,
            }
        };
        // Something the renderer started may still hold its output open: a moment, then stop.
        let last = drawn.recv_timeout(if status.is_some() { Duration::from_secs(2) } else { Duration::ZERO });
        if status.is_none() || last.is_err() {
            let _ = killpg(group, Signal::SIGKILL);
            let _ = child.wait();
        }
        match (status, last) {
            (Some(status), Ok(last)) if status.success() => Some(last),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::os::unix::fs::PermissionsExt;
    use std::sync::{Arc, Mutex};

    /// A screen the test can read back.
    #[derive(Clone, Default)]
    struct Screen(Arc<Mutex<Vec<u8>>>);
    impl Write for Screen {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// An extension whose renderer is the shell script `body`.
    fn renderer(test: &str, body: &str) -> Ext {
        let base = std::env::temp_dir().join(format!("balaur-render-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let dir = base.join("look");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("render"), format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(dir.join("render"), std::fs::Permissions::from_mode(0o755)).unwrap();
        crate::ext::scan(&[base], &mut Vec::new()).remove(0)
    }

    /// Runs `events` through the renderer `body`: what reached the screen, and how it ended.
    fn run(test: &str, body: &str, events: &[Value], patience: Duration) -> (String, Option<Option<char>>) {
        let ext = renderer(test, body);
        assert!(ext.render);
        let screen = Screen::default();
        let stream = Stream::start(&ext.dir, Box::new(screen.clone())).unwrap();
        events.iter().for_each(|e| stream.send(e));
        let end = stream.finish(patience);
        let _ = std::fs::remove_dir_all(ext.dir.parent().unwrap());
        let drawn = String::from_utf8(screen.0.lock().unwrap().clone()).unwrap();
        (drawn, end)
    }

    #[test]
    fn a_renderer_gets_the_events_and_draws_in_colour_only() {
        // It prints each event's text in bold, then tries to erase the line.
        let body = r#"jq -rj '"\u001b[1m" + .text + "\u001b[0m\u001b[2K"'; echo"#;
        let events = [json!({"type": "thinking", "text": "hm"}), json!({"type": "text", "text": "hello"})];
        let (drawn, end) = run("colour", body, &events, PATIENCE);
        assert_eq!(drawn, "\u{1b}[1mhm\u{1b}[0m?[2K\u{1b}[1mhello\u{1b}[0m?[2K\n");
        assert_eq!(end, Some(Some('\n')));
    }

    #[test]
    fn a_renderer_that_fails_or_never_ends_is_reported() {
        let event = [json!({"type": "text", "text": "x"})];
        let (drawn, end) = run("fails", "cat > /dev/null; printf partial; exit 3", &event, PATIENCE);
        assert_eq!((drawn.as_str(), end), ("partial", None));
        // One that never reads its input and never exits is stopped, with what it started.
        let begun = Instant::now();
        let (_, end) = run("hangs", "sleep 60 & sleep 60", &event, Duration::from_millis(300));
        assert_eq!(end, None);
        assert!(begun.elapsed() < Duration::from_secs(5));
        // One that draws nothing is no failure: hiding a piece is the renderer's choice.
        let (drawn, end) = run("quiet", "cat > /dev/null", &event, PATIENCE);
        assert_eq!((drawn.as_str(), end), ("", Some(None)));
    }

    #[test]
    fn the_last_renderer_found_draws() {
        let base = std::env::temp_dir().join(format!("balaur-render-pick-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        for (folder, name, file) in [("shipped", "look", "render"), ("shipped", "tool", "run"), ("own", "mine", "render"), ("own", "zz", "README.md")] {
            let dir = base.join(folder).join(name);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join(file), "#!/bin/sh\n").unwrap();
            std::fs::set_permissions(dir.join(file), std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let mut notes = Vec::new();
        let both = crate::ext::scan(&[base.join("shipped"), base.join("own")], &mut notes);
        assert_eq!(pick(&both).unwrap().name, "mine");
        // With --safe the person's folder is left out, and the shipped one draws.
        let shipped = crate::ext::scan(&[base.join("shipped")], &mut notes);
        assert_eq!(pick(&shipped).unwrap().name, "look");
        assert!(pick(&[]).is_none());
        let _ = std::fs::remove_dir_all(&base);
    }
}
