//! What balaur asks of tmux when it runs in one of its panes: the text a command left on the
//! screen. A command the person runs with `$` gets the terminal itself, so none of its output
//! passes through balaur. tmux drew it, and is asked afterwards, with its own commands
//! (`display-message`, `capture-pane`): tmux is used as shipped. Outside tmux there is nothing
//! to ask, and the model is told only how the command ended.
//!
//! Where the output starts is found by its text, not by counting lines: tmux lets go of old
//! history in chunks, so the number of lines above the screen can shrink while a command prints.

use std::process::{Command, Stdio};

/// A tmux pane, and how to call the tmux that owns it.
pub struct Pane {
    tmux: Vec<String>,
    id: String,
}

/// The row above the cursor before a command ran: the line the person typed.
pub struct Mark(String);

impl Pane {
    /// The pane balaur runs in; None outside tmux.
    pub fn own() -> Option<Pane> {
        let id = std::env::var("TMUX_PANE").ok().filter(|id| !id.is_empty())?;
        Some(Pane { tmux: vec!["tmux".into()], id })
    }

    fn ask(&self, args: &[&str]) -> Option<String> {
        let out = Command::new(&self.tmux[0]).args(&self.tmux[1..]).args(args).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
        out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
    }

    /// The numbers a format such as `#{cursor_y} #{cursor_x}` stands for.
    fn numbers<const N: usize>(&self, format: &str) -> Option<[i64; N]> {
        let text = self.ask(&["display-message", "-p", "-t", &self.id, format])?;
        let numbers: Vec<i64> = text.split_whitespace().filter_map(|n| n.parse().ok()).collect();
        numbers.try_into().ok()
    }

    /// Rows `from` to `to` as text. Row 0 is the top of the screen, and rows above it, in the
    /// history, are negative. `joined` puts a line the pane wrapped back together.
    fn rows(&self, from: i64, to: i64, joined: bool) -> Option<String> {
        if to < from {
            return Some(String::new());
        }
        let (from, to) = (from.to_string(), to.to_string());
        let mut args = vec!["capture-pane", "-p", "-t", &self.id, "-S", &from, "-E", &to];
        if joined {
            args.push("-J");
        }
        self.ask(&args)
    }

    /// Call it just before the command starts, with the cursor at the start of a line.
    pub fn mark(&self) -> Option<Mark> {
        let [y] = self.numbers("#{cursor_y}")?;
        let row = self.rows(y - 1, y - 1, false)?.trim_end_matches('\n').to_string();
        (!row.is_empty()).then_some(Mark(row))
    }

    /// What the pane shows below the mark: what the command printed, as the person saw it
    /// (colours and redrawn progress lines come out as the final text; a full-screen program
    /// leaves nothing). When the mark is gone, the command printed more than tmux keeps, and
    /// everything tmux still has is its output.
    pub fn since(&self, mark: &Mark) -> Option<String> {
        let [history, y, x] = self.numbers("#{history_size} #{cursor_y} #{cursor_x}")?;
        // The cursor's own row counts only when the output ended without a newline.
        let end = if x > 0 { y } else { y - 1 };
        let all = self.rows(-history, end, false)?;
        match below(&all, &mark.0) {
            Some(row) => self.rows(row as i64 - history, end, true),
            None => Some(format!("[the start scrolled out of tmux's history]\n{}", self.rows(-history, end, true)?)),
        }
    }
}

/// The index of the first row after the last one that reads `mark`.
fn below(rows: &str, mark: &str) -> Option<usize> {
    let rows: Vec<&str> = rows.lines().collect();
    rows.iter().rposition(|row| *row == mark).map(|at| at + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_output_starts_below_the_last_row_that_reads_like_the_mark() {
        assert_eq!(below("old\n> $ ls\na\nb\n", "> $ ls"), Some(2));
        assert_eq!(below("> $ ls\nx\n> $ ls\n", "> $ ls"), Some(3), "the last one, and nothing below it");
        // Backslashes and quotes in what was typed are plain text.
        assert_eq!(below("> $ printf '%s\\n' \"a\"\nout\n", "> $ printf '%s\\n' \"a\""), Some(1));
        assert_eq!(below("a\nb\n", "> $ ls"), None);
    }

    /// A throwaway tmux server, so the person's own sessions are not touched. The pane's
    /// program waits on tmux's channels, so the test knows where it is.
    #[test]
    fn what_a_command_printed_is_read_back_from_tmux() {
        if Command::new("tmux").arg("-V").output().is_err() {
            return; // no tmux here: nothing to try
        }
        let name = format!("balaur-test-{}", std::process::id());
        let tmux = |args: &[&str]| Command::new("tmux").args(["-L", &name, "-f", "/dev/null"]).args(args).output().unwrap();
        // More lines than the history keeps for the second mark; fewer for the first.
        let program = format!(
            "echo typed; tmux -L {name} wait-for -S a; tmux -L {name} wait-for b; seq 1 300; printf '\\033[31mred\\033[0m\\n'; printf tail; \
             tmux -L {name} wait-for -S c; tmux -L {name} wait-for d; echo again; seq 1 3000; tmux -L {name} wait-for -S e; sleep 60"
        );
        tmux(&["set-option", "-g", "history-limit", "500", ";", "new-session", "-d", "-s", "t", "-x", "80", "-y", "24", "sh", "-c", &program]);
        let pane = Pane { tmux: vec!["tmux".into(), "-L".into(), name.clone()], id: "t".into() };

        tmux(&["wait-for", "a"]);
        let mark = pane.mark().expect("a row above the cursor");
        assert_eq!(mark.0, "typed");
        tmux(&["wait-for", "-S", "b"]);
        tmux(&["wait-for", "c"]);
        let shown = pane.since(&mark).unwrap();
        let lines: Vec<&str> = shown.lines().collect();
        assert_eq!((lines.len(), lines[0], lines[299], lines[300], lines[301]), (302, "1", "300", "red", "tail"), "{shown}");

        tmux(&["wait-for", "-S", "d"]);
        tmux(&["wait-for", "e"]);
        let shown = pane.since(&mark).unwrap();
        assert!(shown.starts_with("[the start scrolled out") && shown.trim_end().ends_with("\n3000"), "{}", &shown[..80]);
        tmux(&["kill-server"]);
    }
}
