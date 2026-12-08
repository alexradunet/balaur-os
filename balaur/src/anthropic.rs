//! The Anthropic Messages protocol, over raw HTTP (there is no official Rust SDK), streamed as
//! Server-Sent Events. Request shapes follow platform.claude.com (API version 2026-10-21).
//!
//! Against Anthropic's own API every feature is on: adaptive thinking, effort, prompt caching,
//! the refusal fallback, eager tool-input streaming and mid-session tool changes. Against any
//! other server speaking this protocol (self-hosted, proxies), only the plain Messages fields
//! are sent, and mid-session changes are folded back into the system prompt and tool list.

use crate::provider::{flatten, http_agent, post, Event, Profile, Provider, Reply, Request};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read};

const API_VERSION: &str = "2026-10-21";

pub struct Anthropic {
    profile: Profile,
    /// Talking to api.anthropic.com itself.
    official: bool,
    effort: String,
    fallbacks: bool,
    http: ureq::Agent,
}

impl Anthropic {
    /// BALAUR_EFFORT (high) and BALAUR_FALLBACKS (on; "off" drops the refusal fallback)
    /// apply to Anthropic's own API only.
    pub fn new(profile: Profile) -> Anthropic {
        let official = profile.base_url.starts_with("https://api.anthropic.com");
        let env = |k: &str, d: &str| std::env::var(k).unwrap_or_else(|_| d.to_string());
        // The server-side fallback exists for the current Opus, Sonnet 5.5, Fable and Mythos
        // models; sent for others (Haiku, older models) it would be rejected.
        let m = &profile.model;
        let can_fall_back = ["claude-opus-5", "claude-sonnet-5-5", "claude-fable-5", "claude-mythos-5"].iter().any(|p| m.starts_with(p));
        Anthropic {
            official,
            effort: env("BALAUR_EFFORT", "high"),
            fallbacks: official && can_fall_back && env("BALAUR_FALLBACKS", "on") != "off",
            http: http_agent(),
            profile,
        }
    }

    fn body(&self, req: &Request) -> Value {
        if !self.official {
            let (system, tools, messages) = flatten(req);
            return json!({
                "model": self.profile.model, "max_tokens": 32000, "stream": true,
                "system": system, "tools": tools, "messages": messages,
            });
        }
        // Client tools stream their input as it is written (eager_input_streaming); the
        // client then owns validating it, which parse_sse does.
        let tools: Vec<Value> = req
            .tools
            .iter()
            .map(|t| {
                let mut t = t.clone();
                t["eager_input_streaming"] = json!(true);
                t
            })
            .collect();
        let mut body = json!({
            "model": self.profile.model,
            "max_tokens": 64000,
            "stream": true,
            // One explicit cache breakpoint on the frozen system prompt; the top-level
            // cache_control below caches the growing conversation tail automatically.
            "system": [{"type": "text", "text": req.system, "cache_control": {"type": "ephemeral"}}],
            "tools": tools,
            "messages": req.messages,
            "cache_control": {"type": "ephemeral"},
            "thinking": {"type": "adaptive", "display": "summarized"},
            "output_config": {"effort": self.effort},
        });
        if self.fallbacks {
            // On a safety-classifier refusal, the API retries on a fallback model it picks.
            body["fallbacks"] = json!("default");
        }
        body
    }

    fn betas(&self, req: &Request) -> String {
        let mut betas = Vec::new();
        if self.fallbacks {
            betas.push("server-side-fallback-2026-07-01");
        }
        let adds_tools = req.messages.iter().any(|m| {
            m["role"] == "system"
                && m["content"].as_array().is_some_and(|c| {
                    c.iter().any(|b| b["type"] == "tool_addition" || b["type"] == "tool_removal")
                })
        });
        if self.official && adds_tools {
            betas.push("inline-tools-2026-09-15");
        }
        betas.join(",")
    }
}

impl Provider for Anthropic {
    fn send(&self, req: &Request, on: &mut dyn FnMut(Event)) -> Result<Reply, String> {
        let body = serde_json::to_string(&self.body(req)).map_err(|e| e.to_string())?;
        let mut headers = vec![("anthropic-version", API_VERSION.to_string())];
        if let Some(key) = &self.profile.key {
            headers.push(("x-api-key", key.clone()));
            if !self.official {
                // Some compatible servers and proxies read a bearer token instead.
                headers.push(("authorization", format!("Bearer {key}")));
            }
        }
        let betas = self.betas(req);
        if !betas.is_empty() {
            headers.push(("anthropic-beta", betas));
        }
        let res = post(&self.http, &format!("{}/messages", self.profile.base_url), &headers, &body)?;
        parse_sse(BufReader::new(res.into_body().into_reader()), on)
    }
}

/// Reads one streamed reply. Each content block is rebuilt from its deltas without changing
/// a byte, because thinking blocks must go back exactly as they came.
pub fn parse_sse<R: Read>(reader: BufReader<R>, on: &mut dyn FnMut(Event)) -> Result<Reply, String> {
    let mut blocks: Vec<Value> = Vec::new();
    let mut partial: Vec<String> = Vec::new();
    let mut stop_reason = String::new();
    let mut invalid_input = Vec::new();
    let mut data = String::new();

    for line in reader.lines() {
        let line = line.map_err(|e| format!("stream broke: {e}"))?;
        if let Some(d) = line.strip_prefix("data:") {
            data.push_str(d.trim_start());
            continue;
        }
        if !line.is_empty() {
            continue; // "event:" lines repeat the data's own "type"; comments start with ":"
        }
        if data.is_empty() {
            continue;
        }
        let ev: Value = serde_json::from_str(&data).map_err(|e| format!("bad event {data}: {e}"))?;
        data.clear();
        let i = ev["index"].as_u64().unwrap_or(0) as usize;
        match ev["type"].as_str().unwrap_or("") {
            "content_block_start" => {
                let block = ev["content_block"].clone();
                while blocks.len() <= i {
                    blocks.push(Value::Null);
                    partial.push(String::new());
                }
                blocks[i] = block;
            }
            "content_block_delta" => {
                let d = &ev["delta"];
                let Some(block) = blocks.get_mut(i) else { continue };
                match d["type"].as_str().unwrap_or("") {
                    "text_delta" => {
                        let t = d["text"].as_str().unwrap_or("");
                        append(block, "text", t);
                        on(Event::Text(t));
                    }
                    "thinking_delta" => {
                        let t = d["thinking"].as_str().unwrap_or("");
                        append(block, "thinking", t);
                        on(Event::Thinking(t));
                    }
                    "signature_delta" => append(block, "signature", d["signature"].as_str().unwrap_or("")),
                    "input_json_delta" => partial[i].push_str(d["partial_json"].as_str().unwrap_or("")),
                    "citations_delta" => {
                        if !block["citations"].is_array() {
                            block["citations"] = json!([]);
                        }
                        block["citations"].as_array_mut().unwrap().push(d["citation"].clone());
                    }
                    _ => {}
                }
            }
            "content_block_stop" => {
                if let Some(block) = blocks.get_mut(i) {
                    if block["type"] == "tool_use" {
                        let raw = partial[i].trim();
                        let raw = if raw.is_empty() { "{}" } else { raw };
                        match serde_json::from_str::<Value>(raw) {
                            Ok(v) if v.is_object() => block["input"] = v,
                            _ => {
                                let id = block["id"].as_str().unwrap_or("").to_string();
                                invalid_input.push((id, raw.to_string()));
                                block["input"] = json!({});
                            }
                        }
                    }
                }
            }
            "message_delta" => {
                if let Some(r) = ev["delta"]["stop_reason"].as_str() {
                    stop_reason = r.to_string();
                }
            }
            "message_stop" => break,
            "error" => return Err(format!("API stream error: {}", ev["error"])),
            _ => {} // message_start, ping
        }
    }
    if stop_reason.is_empty() {
        return Err("the stream ended before the reply finished".into());
    }
    blocks.retain(|b| !b.is_null());
    Ok(Reply { content: blocks, stop_reason, invalid_input })
}

fn append(block: &mut Value, field: &str, text: &str) {
    let old = block[field].as_str().unwrap_or("").to_string();
    block[field] = json!(old + text);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rebuilds_text_thinking_and_tool_use() {
        let sse = r#"event: message_start
data: {"type":"message_start","message":{"id":"msg_1","type":"message","role":"assistant","content":[]}}

event: content_block_start
data: {"type":"content_block_start","index":0,"content_block":{"type":"thinking","thinking":"","signature":""}}

event: content_block_delta
data: {"type":"content_block_delta","index":0,"delta":{"type":"thinking_delta","thinking":"Let me "}}

event: content_block_delta
data: {"type":"content_block_delta","index":0,"delta":{"type":"thinking_delta","thinking":"look."}}

event: content_block_delta
data: {"type":"content_block_delta","index":0,"delta":{"type":"signature_delta","signature":"sig=="}}

event: content_block_stop
data: {"type":"content_block_stop","index":0}

event: content_block_start
data: {"type":"content_block_start","index":1,"content_block":{"type":"text","text":""}}

event: ping
data: {"type":"ping"}

event: content_block_delta
data: {"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":"Listing."}}

event: content_block_stop
data: {"type":"content_block_stop","index":1}

event: content_block_start
data: {"type":"content_block_start","index":2,"content_block":{"type":"tool_use","id":"toolu_1","name":"sh","input":{}}}

event: content_block_delta
data: {"type":"content_block_delta","index":2,"delta":{"type":"input_json_delta","partial_json":"{\"command\": \"l"}}

event: content_block_delta
data: {"type":"content_block_delta","index":2,"delta":{"type":"input_json_delta","partial_json":"s -la\"}"}}

event: content_block_stop
data: {"type":"content_block_stop","index":2}

event: message_delta
data: {"type":"message_delta","delta":{"stop_reason":"tool_use"},"usage":{"output_tokens":42}}

event: message_stop
data: {"type":"message_stop"}

"#;
        let mut seen = String::new();
        let reply = parse_sse(BufReader::new(sse.as_bytes()), &mut |e| {
            if let Event::Text(t) = e {
                seen.push_str(t)
            }
        })
        .unwrap();
        assert_eq!(reply.stop_reason, "tool_use");
        assert_eq!(seen, "Listing.");
        assert_eq!(reply.content.len(), 3);
        assert_eq!(reply.content[0]["thinking"], "Let me look.");
        assert_eq!(reply.content[0]["signature"], "sig==");
        assert_eq!(reply.content[2]["input"]["command"], "ls -la");
        assert!(reply.invalid_input.is_empty());
    }

    #[test]
    fn reports_invalid_tool_json_and_truncated_streams() {
        let sse = "data: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"tool_use\",\"id\":\"toolu_9\",\"name\":\"sh\",\"input\":{}}}\n\n\
                   data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"input_json_delta\",\"partial_json\":\"{\\\"command\\\": \\\"ls\"}}\n\n\
                   data: {\"type\":\"content_block_stop\",\"index\":0}\n\n\
                   data: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"max_tokens\"}}\n\n";
        let reply = parse_sse(BufReader::new(sse.as_bytes()), &mut |_| {}).unwrap();
        assert_eq!(reply.stop_reason, "max_tokens");
        assert_eq!(reply.invalid_input[0].0, "toolu_9");

        let cut = "data: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"text\",\"text\":\"\"}}\n\n";
        assert!(parse_sse(BufReader::new(cut.as_bytes()), &mut |_| {}).is_err());
    }
}
