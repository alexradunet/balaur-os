//! The session: an append-only JSONL file holding one Chat Completions message per line,
//! exactly as it is sent to the model that wrote it. Before each model reply, a line without a
//! role says which provider and model wrote it (`{"origin": ...}`): chat::prepare sends a
//! reply's server-specific fields back only to its own server. The system prompt and the tools
//! are not stored: they are rebuilt from system.md and the extensions before every request.
//! Nothing in the file is ever rewritten, so a crash costs at most the line being written.

use serde_json::{json, Value};
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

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
        if fresh && path.exists() {
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            fs::rename(path, path.with_extension(format!("{stamp}.jsonl"))).map_err(err)?;
        }
        let existed = path.exists();
        let mut session = Session {
            path: path.to_path_buf(),
            file: OpenOptions::new().create(true).append(true).open(path).map_err(err)?,
            messages: Vec::new(),
            origins: Vec::new(),
        };
        if existed {
            let reader = BufReader::new(File::open(path).map_err(err)?);
            let mut origin = None;
            for line in reader.lines() {
                // A line cut short by a crash is skipped, not repaired: the file stays append-only.
                match serde_json::from_str::<Value>(&line.map_err(err)?) {
                    Ok(m) if m["role"].is_string() => {
                        let o = origin.take();
                        session.origins.push(if m["role"] == "assistant" { o } else { None });
                        session.messages.push(m);
                    }
                    Ok(m) if m["origin"].is_object() => origin = Some(m["origin"].clone()),
                    _ => {}
                }
            }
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
            self.push(tool_message(&id, "interrupted: balaur stopped before this ran; run it again if it is still needed"))?;
        }
        Ok(())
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

    #[test]
    fn resumes_and_answers_only_the_open_tool_calls() {
        let dir = std::env::temp_dir().join(format!("balaur-test-{}", std::process::id()));
        let path = dir.join("session.jsonl");
        let _ = fs::remove_dir_all(&dir);
        {
            let mut s = Session::open(&path, false).unwrap();
            s.push(json!({"role": "user", "content": "list files"})).unwrap();
            s.push_reply(json!({"role": "assistant", "content": "", "tool_calls": [
                {"id": "c1", "type": "function", "function": {"name": "sh", "arguments": "{\"command\":\"ls\"}"}},
                {"id": "c2", "type": "function", "function": {"name": "sh", "arguments": "{\"command\":\"pwd\"}"}}]}), json!({"provider": "p", "model": "m"}))
                .unwrap();
            s.push(tool_message(&json!("c1"), "a b")).unwrap();
        } // "crash": the second call never ran
        let s = Session::open(&path, false).unwrap();
        assert_eq!(s.messages.len(), 4);
        assert_eq!(s.origins, vec![None, Some(json!({"provider": "p", "model": "m"})), None, None]);
        assert_eq!(s.messages[3]["tool_call_id"], "c2");
        assert!(s.messages[3]["content"].as_str().unwrap().starts_with("interrupted"));
        assert_eq!(Session::open(&path, false).unwrap().messages.len(), 4, "nothing more to answer");
        let fresh = Session::open(&path, true).unwrap();
        assert!(fresh.messages.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }
}
