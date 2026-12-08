//! The OpenAI-style Chat Completions protocol: Mistral, and most self-hosted servers (vLLM,
//! llama.cpp, Ollama, LiteLLM, OpenRouter). balaur's history is in the Anthropic shape, so
//! each request is translated here, and the streamed reply is translated back:
//!   text blocks        <-> message content
//!   tool_use blocks    <-> assistant tool_calls (arguments as a JSON string)
//!   tool_result blocks <-> role "tool" messages
//! Reasoning text (Mistral's "thinking" chunks, `reasoning_content`, `reasoning`) is shown
//! to the person but not kept: these protocols have no way to send it back.

use crate::provider::{flatten, http_agent, post, Event, Profile, Provider, Reply, Request};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read};

pub struct OpenAi {
    profile: Profile,
    http: ureq::Agent,
}

impl OpenAi {
    pub fn new(profile: Profile) -> OpenAi {
        OpenAi { profile, http: http_agent() }
    }
}

impl Provider for OpenAi {
    fn send(&self, req: &Request, on: &mut dyn FnMut(Event)) -> Result<Reply, String> {
        let body = json!({
            "model": self.profile.model,
            "stream": true,
            "messages": translate(req),
            "tools": tools(req),
        });
        let mut headers = Vec::new();
        if let Some(key) = &self.profile.key {
            headers.push(("authorization", format!("Bearer {key}")));
        }
        let url = format!("{}/chat/completions", self.profile.base_url);
        let res = post(&self.http, &url, &headers, &body.to_string())?;
        parse_stream(BufReader::new(res.into_body().into_reader()), on)
    }
}

fn tools(req: &Request) -> Vec<Value> {
    let (_, tools, _) = flatten(req);
    tools
        .iter()
        .map(|t| {
            json!({"type": "function", "function": {
                "name": t["name"], "description": t["description"], "parameters": t["input_schema"]}})
        })
        .collect()
}

/// balaur's Anthropic-shaped history as Chat Completions messages.
pub fn translate(req: &Request) -> Vec<Value> {
    let (system, _, messages) = flatten(req);
    let mut out = vec![json!({"role": "system", "content": system})];
    let mut names = std::collections::HashMap::new(); // tool_use id -> tool name
    for m in &messages {
        let blocks: Vec<Value> = match &m["content"] {
            Value::String(s) => vec![json!({"type": "text", "text": s})],
            Value::Array(a) => a.clone(),
            _ => Vec::new(),
        };
        let text: Vec<&str> = blocks.iter().filter(|b| b["type"] == "text").filter_map(|b| b["text"].as_str()).collect();
        if m["role"] == "assistant" {
            let calls: Vec<Value> = blocks
                .iter()
                .filter(|b| b["type"] == "tool_use")
                .map(|b| {
                    names.insert(b["id"].as_str().unwrap_or("").to_string(), b["name"].clone());
                    json!({"id": b["id"], "type": "function",
                           "function": {"name": b["name"], "arguments": b["input"].to_string()}})
                })
                .collect();
            let mut msg = json!({"role": "assistant", "content": text.join("\n")});
            if !calls.is_empty() {
                msg["tool_calls"] = json!(calls);
            }
            out.push(msg);
        } else {
            for r in blocks.iter().filter(|b| b["type"] == "tool_result") {
                let id = r["tool_use_id"].as_str().unwrap_or("");
                let content = match &r["content"] {
                    Value::String(s) => s.clone(),
                    other => other.to_string(),
                };
                let content = if r["is_error"] == true { format!("[error] {content}") } else { content };
                out.push(json!({"role": "tool", "tool_call_id": id,
                                "name": names.get(id).cloned().unwrap_or(json!("")), "content": content}));
            }
            if !text.is_empty() {
                out.push(json!({"role": "user", "content": text.join("\n\n")}));
            }
        }
    }
    out
}

/// Reads a streamed Chat Completions reply into Anthropic-shaped content blocks.
pub fn parse_stream<R: Read>(reader: BufReader<R>, on: &mut dyn FnMut(Event)) -> Result<Reply, String> {
    let mut text = String::new();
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
        // Reasoning, in the forms servers use: a field of its own, or Mistral's chunks.
        for field in ["reasoning_content", "reasoning"] {
            if let Some(t) = delta[field].as_str() {
                on(Event::Thinking(t));
            }
        }
        match &delta["content"] {
            Value::String(t) => {
                text.push_str(t);
                on(Event::Text(t));
            }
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
                Value::Object(_) => call.2 = tc["function"]["arguments"].to_string(), // Mistral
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

    let mut content = Vec::new();
    if !text.is_empty() {
        content.push(json!({"type": "text", "text": text}));
    }
    let mut invalid_input = Vec::new();
    for (n, (id, name, args)) in calls.into_iter().enumerate() {
        let id = if id.is_empty() { format!("call{n}") } else { id };
        let raw = if args.trim().is_empty() { "{}".to_string() } else { args };
        let input = match serde_json::from_str::<Value>(&raw) {
            Ok(v) if v.is_object() => v,
            _ => {
                invalid_input.push((id.clone(), raw));
                json!({})
            }
        };
        content.push(json!({"type": "tool_use", "id": id, "name": name, "input": input}));
    }
    let has_calls = content.iter().any(|b| b["type"] == "tool_use");
    let stop_reason = match finish.as_str() {
        "tool_calls" | "function_call" if has_calls => "tool_use",
        "length" | "model_length" => "max_tokens",
        "content_filter" => "refusal",
        // Some servers say "stop" even after a tool call.
        _ if has_calls => "tool_use",
        _ => "end_turn",
    };
    Ok(Reply { content, stop_reason: stop_reason.to_string(), invalid_input })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(s: &str) -> Reply {
        parse_stream(BufReader::new(s.as_bytes()), &mut |_| {}).unwrap()
    }

    #[test]
    fn openai_style_fragments() {
        let s = r#"data: {"choices":[{"index":0,"delta":{"role":"assistant","content":"Look"}}]}
data: {"choices":[{"index":0,"delta":{"content":"ing.","reasoning_content":"hmm"}}]}
data: {"choices":[{"index":0,"delta":{"tool_calls":[{"index":0,"id":"call_a","type":"function","function":{"name":"sh","arguments":"{\"comm"}}]}}]}
data: {"choices":[{"index":0,"delta":{"tool_calls":[{"index":0,"function":{"arguments":"and\": \"ls\"}"}}]}}]}
data: {"choices":[{"index":0,"delta":{},"finish_reason":"tool_calls"}]}
data: [DONE]
"#;
        let r = parse(s);
        assert_eq!(r.stop_reason, "tool_use");
        assert_eq!(r.content[0]["text"], "Looking.");
        assert_eq!(r.content[1]["id"], "call_a");
        assert_eq!(r.content[1]["input"]["command"], "ls");
    }

    #[test]
    fn mistral_style_whole_calls_and_thinking_chunks() {
        let s = r#"data: {"choices":[{"index":0,"delta":{"content":[{"type":"thinking","thinking":[{"type":"text","text":"plan"}]}]}}]}
data: {"choices":[{"index":0,"delta":{"tool_calls":[{"id":"D681PevKs","function":{"name":"sh","arguments":{"command":"uname"}}},{"id":"Zx9aaaaaa","function":{"name":"skill","arguments":"{}"}}]},"finish_reason":"tool_calls"}]}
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
        assert_eq!(r.content.len(), 2, "two parallel calls in one chunk, no text");
        assert_eq!(r.content[0]["input"]["command"], "uname");
        assert_eq!(r.content[1]["name"], "skill");
    }

    #[test]
    fn translates_history_both_ways() {
        let tools = vec![json!({"name": "sh", "description": "d", "input_schema": {"type": "object"}})];
        let messages = vec![
            json!({"role": "user", "content": [{"type": "text", "text": "hi"}]}),
            json!({"role": "assistant", "content": [
                {"type": "thinking", "thinking": "x", "signature": "s"},
                {"type": "text", "text": "Checking."},
                {"type": "tool_use", "id": "t1", "name": "sh", "input": {"command": "ls"}}]}),
            json!({"role": "user", "content": [{"type": "tool_result", "tool_use_id": "t1", "content": "a b", "is_error": false}]}),
        ];
        let req = Request { system: "S", tools: &tools, messages: &messages };
        let out = translate(&req);
        let roles: Vec<&str> = out.iter().map(|m| m["role"].as_str().unwrap()).collect();
        assert_eq!(roles, ["system", "user", "assistant", "tool"]);
        assert_eq!(out[2]["content"], "Checking.");
        assert_eq!(out[2]["tool_calls"][0]["function"]["arguments"], r#"{"command":"ls"}"#);
        assert_eq!((out[3]["tool_call_id"].as_str(), out[3]["name"].as_str()), (Some("t1"), Some("sh")));
        assert_eq!(tools_of(&req)[0]["function"]["parameters"]["type"], "object");
    }

    fn tools_of(req: &Request) -> Vec<Value> {
        tools(req)
    }

    #[test]
    fn stop_without_finish_is_an_error() {
        assert!(parse_stream(BufReader::new("data: {\"choices\":[{\"delta\":{\"content\":\"x\"}}]}\n".as_bytes()), &mut |_| {}).is_err());
    }
}
