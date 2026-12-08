//! The session: an append-only JSONL file, replayed as-is on start. Nothing in it is ever
//! rewritten. That keeps the log crash-safe and is also what the API asks for: thinking
//! blocks stay valid only while the history before them is unchanged.
//!
//! Line 1: {"type":"session","system":..., "tools":[...]}   the frozen prompt and tool set
//! Then:   {"type":"message","message":{"role":..., "content":[...]}}

use serde_json::{json, Value};
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

pub struct Session {
    pub path: PathBuf,
    file: File,
    pub system: String,
    pub tools: Vec<Value>,
    pub messages: Vec<Value>,
}

impl Session {
    /// Resumes the session at `path`, or starts one with this system prompt and tool set.
    /// With `fresh`, an existing session is moved aside first (kept, never deleted).
    pub fn open(path: &Path, system: &str, tools: &[Value], fresh: bool) -> Result<Session, String> {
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
            system: system.to_string(),
            tools: tools.to_vec(),
            messages: Vec::new(),
        };
        if existed {
            session.replay()?;
        } else {
            session.write(&json!({"type": "session", "system": system, "tools": tools}))?;
        }
        session.close_dangling_tool_calls()?;
        Ok(session)
    }

    fn replay(&mut self) -> Result<(), String> {
        let reader = BufReader::new(File::open(&self.path).map_err(|e| e.to_string())?);
        for line in reader.lines() {
            let line = line.map_err(|e| e.to_string())?;
            // A line cut short by a crash is skipped, not repaired: the file stays append-only.
            let Ok(entry) = serde_json::from_str::<Value>(&line) else { continue };
            match entry["type"].as_str() {
                Some("session") => {
                    self.system = entry["system"].as_str().unwrap_or("").to_string();
                    self.tools = entry["tools"].as_array().cloned().unwrap_or_default();
                }
                Some("message") => self.messages.push(entry["message"].clone()),
                _ => {}
            }
        }
        Ok(())
    }

    /// After a crash between a tool call and its result, the API would reject the history.
    /// Answer each open call as interrupted (appended, like everything else).
    fn close_dangling_tool_calls(&mut self) -> Result<(), String> {
        let Some(last) = self.messages.last() else { return Ok(()) };
        if last["role"] != "assistant" {
            return Ok(());
        }
        let results: Vec<Value> = tool_uses(last)
            .map(|b| {
                json!({"type": "tool_result", "tool_use_id": b["id"], "is_error": true,
                       "content": "interrupted: balaur stopped before this ran; run it again if it is still needed"})
            })
            .collect();
        if !results.is_empty() {
            self.push(json!({"role": "user", "content": results}))?;
        }
        Ok(())
    }

    pub fn push(&mut self, message: Value) -> Result<(), String> {
        self.write(&json!({"type": "message", "message": message}))?;
        self.messages.push(message);
        Ok(())
    }

    fn write(&mut self, entry: &Value) -> Result<(), String> {
        let line = serde_json::to_string(entry).map_err(|e| e.to_string())? + "\n";
        self.file.write_all(line.as_bytes()).map_err(|e| e.to_string())?;
        self.file.sync_data().map_err(|e| e.to_string())
    }
}

pub fn tool_uses(message: &Value) -> impl Iterator<Item = &Value> {
    message["content"].as_array().into_iter().flatten().filter(|b| b["type"] == "tool_use")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resumes_and_answers_a_dangling_tool_call() {
        let dir = std::env::temp_dir().join(format!("balaur-test-{}", std::process::id()));
        let path = dir.join("session.jsonl");
        let _ = fs::remove_dir_all(&dir);
        {
            let mut s = Session::open(&path, "sys", &[json!({"name": "sh"})], false).unwrap();
            s.push(json!({"role": "user", "content": "list files"})).unwrap();
            s.push(json!({"role": "assistant", "content": [
                {"type": "tool_use", "id": "toolu_1", "name": "sh", "input": {"command": "ls"}}]}))
                .unwrap();
        } // "crash": the tool never ran
        let s = Session::open(&path, "other", &[], false).unwrap();
        assert_eq!(s.system, "sys", "the frozen prompt wins over the new one");
        assert_eq!(s.messages.len(), 3);
        assert_eq!(s.messages[2]["content"][0]["tool_use_id"], "toolu_1");
        assert_eq!(s.messages[2]["content"][0]["is_error"], true);
        let fresh = Session::open(&path, "new", &[], true).unwrap();
        assert!(fresh.messages.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }
}
