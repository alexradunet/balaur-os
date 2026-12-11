//! The session: an append-only JSONL file holding one Chat Completions message per line,
//! exactly as it is sent to the model that wrote it. Before each model reply, a line without a
//! role says which provider and model wrote it (`{"origin": ...}`): chat::prepare sends a
//! reply's server-specific fields back only to its own server. The system prompt and the tools
//! are not stored: they are rebuilt from system.md and the extensions before every request.
//! Nothing in the file is ever rewritten, so a crash costs at most the line being written: a
//! line cut short is skipped when the file is read, and the next message starts a new line.
//! The file holds everything the agent read and ran, so only its owner may read it, and one
//! balaur at a time writes to it (a lock).
//!
//! Compaction appends a line without a role, `{"compacted": "<summary>"}`. Reading the file,
//! everything before that line is let go and the summary takes its place, so the model gets
//! the summary and what came after it. The file itself still holds the whole history.

use serde_json::{json, Value};
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

/// Put before a summary, so the model knows the history was cut.
pub const SUMMARY_HEAD: &str = "The conversation so far was compacted to save context. This is its summary, \
    written by you. The whole log is still in the session file, if you need an exact detail:";

pub struct Session {
    pub path: PathBuf,
    file: File,
    pub messages: Vec<Value>,
    /// Who wrote each message: the provider and model for a model's reply, else None.
    pub origins: Vec<Option<Value>>,
}

impl Session {
    /// Resumes the session at `path`, or starts an empty one. With `fresh`, an existing
    /// session is moved aside first (kept, never deleted).
    pub fn open(path: &Path, fresh: bool) -> Result<Session, String> {
        let err = |e: std::io::Error| format!("{}: {e}", path.display());
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(err)?;
        }
        let mut file = locked(path)?;
        // The lock comes first: a session another balaur is writing to is never moved aside.
        if fresh && file.metadata().map_err(err)?.len() > 0 {
            set_aside(path).map_err(err)?;
            file = locked(path)?;
        }
        let mut session = Session { path: path.to_path_buf(), file, messages: Vec::new(), origins: Vec::new() };
        let bytes = fs::read(path).map_err(err)?;
        let mut origin = None;
        for line in bytes.split(|b| *b == b'\n') {
            // A line cut short by a crash doesn't parse (it may even end inside a character):
            // it is skipped, not repaired. The file stays append-only.
            match serde_json::from_slice::<Value>(line) {
                Ok(m) if m["role"].is_string() => {
                    let o = origin.take();
                    session.origins.push(if m["role"] == "assistant" { o } else { None });
                    session.messages.push(m);
                }
                Ok(m) if m["origin"].is_object() => origin = Some(m["origin"].clone()),
                Ok(m) if m["compacted"].is_string() => {
                    session.start_from(m["compacted"].as_str().unwrap_or(""));
                    origin = None;
                }
                _ => {}
            }
        }
        // After such a line, the next message must not be glued onto the fragment.
        if bytes.last().is_some_and(|b| *b != b'\n') {
            session.file.write_all(b"\n").map_err(err)?;
        }
        session.close_dangling_tool_calls()?;
        Ok(session)
    }

    /// After a crash between a tool call and its result, the server would reject the history:
    /// every call needs an answer. Each open call is answered as interrupted (appended, like
    /// everything else).
    fn close_dangling_tool_calls(&mut self) -> Result<(), String> {
        let Some(i) = self.messages.iter().rposition(|m| m["role"] == "assistant") else { return Ok(()) };
        let answered: Vec<&Value> = self.messages[i + 1..].iter().map(|m| &m["tool_call_id"]).collect();
        let open: Vec<Value> =
            tool_calls(&self.messages[i]).map(|c| c["id"].clone()).filter(|id| !answered.contains(&id)).collect();
        for id in open {
            // Whether it ran, and how far, is unknown: the model must look before it repeats it.
            self.push(tool_message(&id, "interrupted: balaur stopped while this was running or before it ran. Check what it did before running it again."))?;
        }
        Ok(())
    }

    /// Starts an empty session in place of this one, for a balaur that is already running
    /// (/new): what `open` does with `fresh`. The log so far is moved aside and kept; the
    /// file it went to is returned. A session with nothing in it stays as it is.
    pub fn fresh(&mut self) -> Result<Option<PathBuf>, String> {
        let path = self.path.clone();
        let err = |e: std::io::Error| format!("{}: {e}", path.display());
        let mut kept = None;
        if self.file.metadata().map_err(err)?.len() > 0 {
            kept = Some(set_aside(&path).map_err(err)?);
            // The old log stays locked until the new one is: there is no moment without a lock.
            self.file = locked(&path)?;
        }
        self.messages.clear();
        self.origins.clear();
        Ok(kept)
    }

    /// Replaces the history with `summary`: the line goes to the file, and the messages before
    /// it are no longer sent.
    pub fn compact(&mut self, summary: &str) -> Result<(), String> {
        let line = json!({"compacted": summary}).to_string() + "\n";
        self.file.write_all(line.as_bytes()).map_err(|e| e.to_string())?;
        self.file.sync_data().map_err(|e| e.to_string())?;
        self.start_from(summary);
        Ok(())
    }

    /// The history a summary stands for: the summary as the person's message and a short
    /// answer, so the person's next message follows a reply, as servers expect.
    fn start_from(&mut self, summary: &str) {
        self.messages = vec![
            json!({"role": "user", "content": format!("{SUMMARY_HEAD}\n\n{summary}")}),
            json!({"role": "assistant", "content": "I have the summary and continue from it."}),
        ];
        self.origins = vec![None, None];
    }

    pub fn push(&mut self, message: Value) -> Result<(), String> {
        self.write(message, None)
    }

    /// A model's reply, with the provider and model that wrote it (Profile::origin).
    pub fn push_reply(&mut self, message: Value, origin: Value) -> Result<(), String> {
        self.write(message, Some(origin))
    }

    fn write(&mut self, message: Value, origin: Option<Value>) -> Result<(), String> {
        let mut lines = String::new();
        if let Some(o) = &origin {
            lines += &(json!({"origin": o}).to_string() + "\n");
        }
        lines += &(serde_json::to_string(&message).map_err(|e| e.to_string())? + "\n");
        self.file.write_all(lines.as_bytes()).map_err(|e| e.to_string())?;
        self.file.sync_data().map_err(|e| e.to_string())?;
        self.messages.push(message);
        self.origins.push(origin);
        Ok(())
    }
}

/// Opens the log at `path` for appending and locks it. Two balaurs on one log (the console
/// and an SSH login) would mix their messages.
fn locked(path: &Path) -> Result<File, String> {
    let file = OpenOptions::new().create(true).append(true).mode(0o600).open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(_) => Err(format!("{} is in use by another balaur; only one at a time can write to a session", path.display())),
    }
}

/// The name a log set aside now gets: the live log's, with the time in it. A name already
/// taken is never reused (a rename would replace the log that has it): two logs set aside
/// within one second get stamps one second apart. Only the balaur that holds the live log's
/// lock sets its logs aside, so no one else takes the name in between.
fn aside(path: &Path) -> PathBuf {
    let mut stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    loop {
        let kept = path.with_extension(format!("{stamp}.jsonl"));
        if !kept.exists() {
            return kept;
        }
        stamp += 1;
    }
}

/// Moves the log at `path` aside, under a name with the time in it: kept, never deleted.
fn set_aside(path: &Path) -> std::io::Result<PathBuf> {
    let kept = aside(path);
    fs::rename(path, &kept)?;
    Ok(kept)
}

/// The tool calls in an assistant message.
pub fn tool_calls(message: &Value) -> impl Iterator<Item = &Value> {
    message["tool_calls"].as_array().into_iter().flatten()
}

/// The answer to one tool call.
pub fn tool_message(id: &Value, text: &str) -> Value {
    json!({"role": "tool", "tool_call_id": id, "content": text})
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Opens a log that an earlier `Session` of the same test has let go of. Tests run side by
    /// side, and a process that another test is starting holds a copy of every open file until
    /// it has started: for that moment the log still looks locked.
    fn open(path: &Path, fresh: bool) -> Session {
        for _ in 0..200 {
            match Session::open(path, fresh) {
                Err(e) if e.contains("in use") => std::thread::sleep(std::time::Duration::from_millis(10)),
                other => return other.unwrap(),
            }
        }
        panic!("{} stayed locked", path.display());
    }

    #[test]
    fn resumes_and_answers_only_the_open_tool_calls() {
        let dir = std::env::temp_dir().join(format!("balaur-test-{}", std::process::id()));
        let path = dir.join("session.jsonl");
        let _ = fs::remove_dir_all(&dir);
        {
            let mut s = open(&path, false);
            s.push(json!({"role": "user", "content": "list files"})).unwrap();
            s.push_reply(json!({"role": "assistant", "content": "", "tool_calls": [
                {"id": "c1", "type": "function", "function": {"name": "sh", "arguments": "{\"command\":\"ls\"}"}},
                {"id": "c2", "type": "function", "function": {"name": "sh", "arguments": "{\"command\":\"pwd\"}"}}]}), json!({"provider": "p", "model": "m"}))
                .unwrap();
            s.push(tool_message(&json!("c1"), "a b")).unwrap();
        } // "crash": the second call never ran
        let s = open(&path, false);
        assert_eq!(s.messages.len(), 4);
        assert_eq!(s.origins, vec![None, Some(json!({"provider": "p", "model": "m"})), None, None]);
        assert_eq!(s.messages[3]["tool_call_id"], "c2");
        assert!(s.messages[3]["content"].as_str().unwrap().starts_with("interrupted"));
        drop(s); // the lock goes with it
        assert_eq!(open(&path, false).messages.len(), 4, "nothing more to answer");
        let fresh = open(&path, true);
        assert!(fresh.messages.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_running_session_starts_fresh_and_keeps_the_log_it_had() {
        let dir = std::env::temp_dir().join(format!("balaur-fresh-{}", std::process::id()));
        let path = dir.join("session.jsonl");
        let _ = fs::remove_dir_all(&dir);
        let mut s = open(&path, false);
        assert_eq!(s.fresh().unwrap(), None, "an empty session is not moved aside");
        s.push(json!({"role": "user", "content": "the old talk"})).unwrap();
        let kept = s.fresh().unwrap().expect("the log is moved aside");
        assert!(s.messages.is_empty() && s.origins.is_empty());
        assert!(fs::read_to_string(&kept).unwrap().contains("the old talk"), "the old log is kept whole");
        assert_eq!(fs::read_to_string(&path).unwrap(), "", "the new log starts empty");
        // The new log is this balaur's, and locked like the old one was.
        assert!(Session::open(&path, false).is_err_and(|e| e.contains("in use")));
        s.push(json!({"role": "user", "content": "the new talk"})).unwrap();
        drop(s);
        let again = open(&path, false);
        assert_eq!(again.messages, vec![json!({"role": "user", "content": "the new talk"})]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn two_logs_set_aside_in_one_second_are_both_kept() {
        let dir = std::env::temp_dir().join(format!("balaur-aside-{}", std::process::id()));
        let path = dir.join("session.jsonl");
        let _ = fs::remove_dir_all(&dir);
        let mut s = open(&path, false);
        let mut kept = Vec::new();
        // Three in a row: at least two of them fall in the same second.
        for talk in ["the first talk", "the second talk", "the third talk"] {
            s.push(json!({"role": "user", "content": talk})).unwrap();
            kept.push((s.fresh().unwrap().expect("the log is moved aside"), talk));
        }
        for (file, talk) in &kept {
            assert!(fs::read_to_string(file).unwrap().contains(talk), "{} lost {talk}", file.display());
        }
        assert!(kept[0].0 != kept[1].0 && kept[1].0 != kept[2].0 && kept[0].0 != kept[2].0, "{kept:?}");
        drop(s);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_compacted_log_sends_only_the_summary_and_what_follows() {
        let dir = std::env::temp_dir().join(format!("balaur-compact-{}", std::process::id()));
        let path = dir.join("session.jsonl");
        let _ = fs::remove_dir_all(&dir);
        {
            let mut s = open(&path, false);
            s.push(json!({"role": "user", "content": "old question"})).unwrap();
            s.push_reply(json!({"role": "assistant", "content": "old answer"}), json!({"provider": "p", "model": "m"})).unwrap();
            s.compact("the person asked an old question").unwrap();
            assert_eq!(s.messages.len(), 2);
            s.push(json!({"role": "user", "content": "new question"})).unwrap();
        }
        let s = open(&path, false);
        let said: Vec<&str> = s.messages.iter().map(|m| m["content"].as_str().unwrap()).collect();
        assert_eq!(said.len(), 3, "{said:?}");
        assert!(said[0].starts_with(SUMMARY_HEAD) && said[0].ends_with("the person asked an old question"));
        assert_eq!((s.messages[1]["role"].as_str(), said[2]), (Some("assistant"), "new question"));
        assert_eq!(s.origins, vec![None, None, None]);
        let log = fs::read_to_string(&path).unwrap();
        assert!(log.contains("old answer"), "the file keeps the whole history");
        drop(s);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_torn_line_costs_only_itself() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("balaur-torn-{}", std::process::id()));
        let path = dir.join("session.jsonl");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        // A whole message, then one cut by a crash in the middle of a two-byte character.
        let mut bytes = b"{\"role\":\"user\",\"content\":\"one\"}\n{\"role\":\"assistant\",\"content\":\"caf".to_vec();
        bytes.push(0xc3);
        fs::write(&path, bytes).unwrap();
        {
            let mut s = open(&path, false);
            assert_eq!(s.messages.len(), 1, "the torn line is skipped");
            s.push(json!({"role": "user", "content": "two"})).unwrap();
            // The log is one balaur's at a time, and --new does not take it from the one writing.
            let log = fs::read(&path).unwrap();
            assert!(Session::open(&path, false).is_err_and(|e| e.contains("in use")));
            assert!(Session::open(&path, true).is_err_and(|e| e.contains("in use")));
            assert_eq!(fs::read(&path).unwrap(), log, "the log was not moved aside");
        }
        let s = open(&path, false);
        assert_eq!(s.messages.len(), 2, "the message after the torn line is kept");
        assert_eq!(s.messages[1]["content"], "two");
        drop(s);
        let fresh = open(&path, true);
        assert_eq!(fs::metadata(&fresh.path).unwrap().permissions().mode() & 0o777, 0o600);
        let _ = fs::remove_dir_all(&dir);
    }
}
