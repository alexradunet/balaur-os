//! The one wire protocol balaur speaks: OpenAI-style Chat Completions, streamed as server-sent
//! events. Hosted services and self-hosted servers (llama.cpp, vLLM, Ollama, LiteLLM) share it,
//! so a model is reachable as long as its server speaks it. Anything else goes through a server
//! that translates, outside balaur.
//!
//! balaur's history is kept in this same shape (session.rs), so a request is the system prompt,
//! the logged messages as they are, and the current tools. An assistant message goes back
//! exactly as the server sent it, reasoning included, in whichever field the server used
//! (`reasoning_content` or `reasoning`): some models need their earlier reasoning to carry on
//! a tool loop, and a server only sends a field it understands.

use crate::provider::Profile;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read};
use std::thread::sleep;
use std::time::Duration;

/// What the person sees while a reply streams in.
pub enum Event<'a> {
    Text(&'a str),
    Thinking(&'a str),
}

pub struct Reply {
    /// The assistant message to log and send back: role, content, tool_calls, reasoning.
    pub message: Value,
    /// Why the reply ended: "stop", "tool_calls", "length" or "content_filter".
    pub finish: String,
}

pub struct Client {
    pub profile: Profile,
    http: ureq::Agent,
}

impl Client {
    pub fn new(profile: Profile) -> Client {
        Client { profile, http: ureq::Agent::config_builder().http_status_as_error(false).build().into() }
    }

    /// `tools` are `{name, description, parameters}`, as in an extension's tool.json.
    pub fn send(&self, system: &str, tools: &[Value], messages: &[Value], on: &mut dyn FnMut(Event)) -> Result<Reply, String> {
        let body = body(&self.profile, system, tools, messages).to_string();
        let mut headers = Vec::new();
        if let Some(key) = &self.profile.key {
            headers.push(("authorization", format!("Bearer {key}")));
        }
        let url = format!("{}/chat/completions", self.profile.base_url);
        let res = post(&self.http, &url, &headers, &body).map_err(|(status, e)| match (status, &self.profile.key) {
            (401 | 403, None) => format!("{e}\n(no API key was sent: put one in {})", self.profile.key_file),
            _ => e,
        })?;
        parse_stream(BufReader::new(res.into_body().into_reader()), on)
    }
}

pub fn body(profile: &Profile, system: &str, tools: &[Value], messages: &[Value]) -> Value {
    // The profile's extra fields first, so they can never replace the ones balaur relies on.
    let mut body = profile.extra.clone();
    let mut all = vec![json!({"role": "system", "content": system})];
    all.extend(messages.iter().cloned());
    let tools: Vec<Value> = tools.iter().map(|t| json!({"type": "function", "function": t})).collect();
    body.insert("model".into(), json!(profile.model));
    body.insert("stream".into(), json!(true));
    body.insert("messages".into(), json!(all));
    body.insert("tools".into(), json!(tools));
    Value::Object(body)
}

/// POSTs `body` and returns the response once it is a 200, retrying rate limits (429), server
/// errors (5xx) and network failures with growing waits. An error carries the HTTP status
/// (0 when the server was never reached).
fn post(http: &ureq::Agent, url: &str, headers: &[(&str, String)], body: &str) -> Result<ureq::http::Response<ureq::Body>, (u16, String)> {
    let mut wait = 2;
    for attempt in 1..=5 {
        let mut call = http.post(url).header("content-type", "application/json");
        for (k, v) in headers {
            call = call.header(*k, v);
        }
        let res = match call.send(body) {
            Ok(res) => res,
            Err(e) if attempt < 5 => {
                eprintln!("\n[network error: {e}; retrying in {wait}s]");
                sleep(Duration::from_secs(wait));
                wait *= 2;
                continue;
            }
            Err(e) => return Err((0, format!("network error talking to {url}: {e}"))),
        };
        let status = res.status().as_u16();
        if status == 200 {
            return Ok(res);
        }
        let retry_after = res.headers().get("retry-after").and_then(|v| v.to_str().ok()).and_then(|v| v.parse::<u64>().ok());
        let text = res.into_body().read_to_string().unwrap_or_default();
        if (status == 429 || status >= 500) && attempt < 5 {
            let secs = retry_after.unwrap_or(wait);
            eprintln!("\n[{url} answered {status}; retrying in {secs}s]");
            sleep(Duration::from_secs(secs));
            wait *= 2;
            continue;
        }
        return Err((status, format!("{url} answered {status}: {text}")));
    }
    unreachable!()
}

/// Reads a streamed reply into one assistant message.
pub fn parse_stream<R: Read>(reader: BufReader<R>, on: &mut dyn FnMut(Event)) -> Result<Reply, String> {
    let mut text = String::new();
    // Reasoning is kept in the field it arrived in, to be sent back the same way.
    let mut reasoning = [("reasoning_content", String::new()), ("reasoning", String::new())];
    // (id, name, arguments) per tool-call index.
    let mut calls: Vec<(String, String, String)> = Vec::new();
    let mut finish = String::new();
    for line in reader.lines() {
        let line = line.map_err(|e| format!("stream broke: {e}"))?;
        let Some(data) = line.strip_prefix("data:").map(str::trim) else { continue };
        if data == "[DONE]" {
            break;
        }
        let chunk: Value = serde_json::from_str(data).map_err(|e| format!("bad chunk {data}: {e}"))?;
        if !chunk["error"].is_null() {
            return Err(format!("stream error: {}", chunk["error"]));
        }
        let choice = &chunk["choices"][0];
        let delta = &choice["delta"];
        for (field, kept) in reasoning.iter_mut() {
            if let Some(t) = delta[*field].as_str() {
                kept.push_str(t);
                on(Event::Thinking(t));
            }
        }
        match &delta["content"] {
            Value::String(t) => {
                text.push_str(t);
                on(Event::Text(t));
            }
            // Some servers (Mistral's) send content as chunks, with reasoning as "thinking"
            // chunks. Those are shown, not kept: there is no common way to send them back.
            Value::Array(chunks) => {
                for c in chunks {
                    match c["type"].as_str() {
                        Some("text") => {
                            let t = c["text"].as_str().unwrap_or("");
                            text.push_str(t);
                            on(Event::Text(t));
                        }
                        Some("thinking") => {
                            for part in c["thinking"].as_array().into_iter().flatten() {
                                on(Event::Thinking(part["text"].as_str().unwrap_or("")));
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
        for (n, tc) in delta["tool_calls"].as_array().into_iter().flatten().enumerate() {
            let i = tc["index"].as_u64().map(|i| i as usize).unwrap_or(n);
            while calls.len() <= i {
                calls.push(Default::default());
            }
            let call = &mut calls[i];
            if let Some(id) = tc["id"].as_str().filter(|s| !s.is_empty()) {
                call.0 = id.to_string();
            }
            if let Some(name) = tc["function"]["name"].as_str().filter(|s| !s.is_empty()) {
                call.1 = name.to_string();
            }
            match &tc["function"]["arguments"] {
                Value::String(s) => call.2.push_str(s),
                // Some servers send the arguments whole, as an object, not as a string.
                args @ Value::Object(_) => call.2 = args.to_string(),
                _ => {}
            }
        }
        if let Some(f) = choice["finish_reason"].as_str() {
            finish = f.to_string();
        }
    }
    if finish.is_empty() {
        return Err("the stream ended before the reply finished".into());
    }
    if finish == "error" {
        return Err("the server reported an error while generating".into());
    }

    let mut message = json!({"role": "assistant", "content": text});
    for (field, kept) in reasoning {
        if !kept.is_empty() {
            message[field] = json!(kept);
        }
    }
    // A server that leaves out call ids still needs them matched to results: make some up.
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let calls: Vec<Value> = calls
        .into_iter()
        .enumerate()
        .map(|(n, (id, name, args))| {
            let id = if id.is_empty() { format!("call{stamp}{n}") } else { id };
            let args = if args.trim().is_empty() { "{}".to_string() } else { args };
            json!({"id": id, "type": "function", "function": {"name": name, "arguments": args}})
        })
        .collect();
    let finish = match finish.as_str() {
        "length" | "model_length" => "length",
        "content_filter" => "content_filter",
        // Some servers say "stop" even after a tool call.
        _ if !calls.is_empty() => "tool_calls",
        _ => "stop",
    };
    if !calls.is_empty() {
        message["tool_calls"] = json!(calls);
    }
    Ok(Reply { message, finish: finish.to_string() })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(s: &str) -> Reply {
        parse_stream(BufReader::new(s.as_bytes()), &mut |_| {}).unwrap()
    }

    #[test]
    fn fragments_and_reasoning_kept_in_their_field() {
        let s = r#"data: {"choices":[{"index":0,"delta":{"role":"assistant","reasoning_content":"hmm, "}}]}
data: {"choices":[{"index":0,"delta":{"reasoning_content":"ls","content":"Look"}}]}
data: {"choices":[{"index":0,"delta":{"content":"ing."}}]}
data: {"choices":[{"index":0,"delta":{"tool_calls":[{"index":0,"id":"call_a","type":"function","function":{"name":"sh","arguments":"{\"comm"}}]}}]}
data: {"choices":[{"index":0,"delta":{"tool_calls":[{"index":0,"function":{"arguments":"and\": \"ls\"}"}}]}}]}
data: {"choices":[{"index":0,"delta":{},"finish_reason":"tool_calls"}]}
data: [DONE]
"#;
        let r = parse(s);
        assert_eq!(r.finish, "tool_calls");
        assert_eq!(r.message["content"], "Looking.");
        assert_eq!(r.message["reasoning_content"], "hmm, ls");
        assert!(r.message.get("reasoning").is_none());
        assert_eq!(r.message["tool_calls"][0]["id"], "call_a");
        assert_eq!(r.message["tool_calls"][0]["function"]["arguments"], r#"{"command": "ls"}"#);
    }

    #[test]
    fn whole_calls_thinking_chunks_and_missing_ids() {
        let s = r#"data: {"choices":[{"index":0,"delta":{"content":[{"type":"thinking","thinking":[{"type":"text","text":"plan"}]}]}}]}
data: {"choices":[{"index":0,"delta":{"tool_calls":[{"id":"D681PevKs","function":{"name":"sh","arguments":{"command":"uname"}}},{"function":{"name":"skill","arguments":""}}]},"finish_reason":"stop"}]}
data: [DONE]
"#;
        let mut thought = String::new();
        let r = parse_stream(BufReader::new(s.as_bytes()), &mut |e| {
            if let Event::Thinking(t) = e {
                thought.push_str(t)
            }
        })
        .unwrap();
        assert_eq!(thought, "plan");
        assert_eq!(r.finish, "tool_calls", "a call means tool_calls, whatever the server said");
        let calls = r.message["tool_calls"].as_array().unwrap();
        assert_eq!(calls[0]["function"]["arguments"], r#"{"command":"uname"}"#);
        assert!(calls[1]["id"].as_str().unwrap().starts_with("call"));
        assert_eq!(calls[1]["function"]["arguments"], "{}");
        assert!(r.message.get("reasoning_content").is_none(), "thinking chunks are shown, not kept");
    }

    #[test]
    fn body_shape_and_extra_fields() {
        let profile = Profile {
            name: "t".into(),
            base_url: "http://x/v1".into(),
            model: "m".into(),
            key: None,
            key_file: String::new(),
            extra: serde_json::from_str(r#"{"max_tokens": 100, "stream": false}"#).unwrap(),
        };
        let tools = vec![json!({"name": "sh", "description": "d", "parameters": {"type": "object"}})];
        let messages = vec![json!({"role": "user", "content": "hi"})];
        let b = body(&profile, "S", &tools, &messages);
        assert_eq!((b["stream"].as_bool(), b["max_tokens"].as_u64()), (Some(true), Some(100)));
        assert_eq!(b["messages"][0], json!({"role": "system", "content": "S"}));
        assert_eq!(b["messages"][1]["content"], "hi");
        assert_eq!(b["tools"][0]["function"]["parameters"]["type"], "object");
    }

    #[test]
    fn a_stream_without_a_finish_is_an_error() {
        assert!(parse_stream(BufReader::new("data: {\"choices\":[{\"delta\":{\"content\":\"x\"}}]}\n".as_bytes()), &mut |_| {}).is_err());
    }
}
