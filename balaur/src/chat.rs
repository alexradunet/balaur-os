//! The one wire protocol balaur speaks: OpenAI-style Chat Completions, streamed as server-sent
//! events. Hosted services and self-hosted servers (llama.cpp, vLLM, Ollama, LiteLLM) share it,
//! so a model is reachable as long as its server speaks it. Anything else goes through a server
//! that translates, outside balaur.
//!
//! One rule lets balaur work with servers it knows nothing about: **a reply goes back exactly as
//! it came to the server and model that wrote it, and cut down to the standard fields for anyone
//! else.** Servers attach things they need back to their replies (reasoning, a signature on a
//! tool call, reasoning as content chunks) under names that differ between servers and change
//! over time. balaur keeps every field, known or not (`parse_stream`), and `prepare` decides per
//! request what each server gets.

use crate::provider::{Profile, Reasoning};
use serde_json::{json, Map, Value};
use std::io::{BufRead, BufReader, Read};
use std::thread::sleep;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The plain-text reasoning fields servers stream. They are shown to the person, dimmed.
const REASONING: [&str; 2] = ["reasoning_content", "reasoning"];

/// Logged and sent in place of a reply with no text and no tool calls: some servers reject an
/// empty assistant turn.
const EMPTY: &str = "(empty reply)";

/// What the person sees while a reply streams in.
pub enum Event<'a> {
    Text(&'a str),
    Thinking(&'a str),
}

pub struct Reply {
    /// The assistant message to log and send back: role, content, tool_calls, and every other
    /// field the server sent.
    pub message: Value,
    /// "stop" (done), "tool_calls" (run them), or why the reply stopped early: "length",
    /// "content_filter", or any other reason the server gave.
    pub finish: String,
    /// The server's token counts (`prompt_tokens`, `completion_tokens`, ...), if it sent them.
    pub usage: Option<Value>,
}

pub struct Client {
    pub profile: Profile,
    http: ureq::Agent,
    /// How many times a request is tried before giving up (5; the setup test uses 1).
    pub attempts: u32,
}

impl Client {
    pub fn new(profile: Profile) -> Client {
        // No limit on a whole reply: a slow model may stream for many minutes. What counts as
        // failure is silence: `idle_timeout` seconds without a byte. That also covers a server
        // still reading a long prompt before it answers at all.
        let http = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_connect(Some(Duration::from_secs(30)))
            .timeout_per_read(Some(Duration::from_secs(profile.idle_timeout)))
            .build()
            .into();
        Client { profile, http, attempts: 5 }
    }

    /// The model names the server lists at `/models`, if it lists any.
    pub fn models(&self) -> Option<Vec<String>> {
        let mut req = self.http.get(format!("{}/models", self.profile.base_url));
        if let Some(key) = &self.profile.key {
            req = req.header("authorization", format!("Bearer {key}"));
        }
        let text = req.call().ok()?.into_body().read_to_string().ok()?;
        let list: Value = serde_json::from_str(&text).ok()?;
        let ids: Vec<String> = list["data"].as_array()?.iter().filter_map(|m| m["id"].as_str().map(String::from)).collect();
        (!ids.is_empty()).then_some(ids)
    }

    /// `tools` are `{name, description, parameters}`, as in an extension's tool.json; `history`
    /// comes from `prepare`.
    pub fn send(&self, system: &str, tools: &[Value], history: &[Value], on: &mut dyn FnMut(Event)) -> Result<Reply, String> {
        let p = &self.profile;
        let body = body(p, system, tools, history).to_string();
        let mut headers: Vec<(&str, String)> = p.headers.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
        if let Some(key) = &p.key {
            if !headers.iter().any(|(k, _)| k.eq_ignore_ascii_case("authorization")) {
                headers.push(("authorization", format!("Bearer {key}")));
            }
        }
        let url = format!("{}/chat/completions", p.base_url);
        let res = post(&self.http, &url, &headers, &body, p.idle_timeout, self.attempts).map_err(|(status, e)| match status {
            401 | 403 if p.key.is_none() => format!("{e}\n(no API key was sent: put one in {})", p.key_file),
            400..=499 if context_full(&e) => format!(
                "{e}\n(the conversation no longer fits the model's context window: start fresh with `balaur --new`, \
                 or give the server a bigger context)"
            ),
            _ => e,
        })?;
        parse_stream(BufReader::new(res.into_body().into_reader()), on)
    }
}

pub fn body(profile: &Profile, system: &str, tools: &[Value], history: &[Value]) -> Value {
    // The profile's extra fields first, so they can never replace the ones balaur relies on.
    let mut body = profile.extra.clone();
    if profile.usage && !body.contains_key("stream_options") {
        body.insert("stream_options".into(), json!({"include_usage": true}));
    }
    let mut all = vec![json!({"role": "system", "content": system})];
    all.extend(history.iter().cloned());
    let tools: Vec<Value> = tools.iter().map(|t| json!({"type": "function", "function": t})).collect();
    body.insert("model".into(), json!(profile.model));
    body.insert("stream".into(), json!(true));
    body.insert("messages".into(), json!(all));
    body.insert("tools".into(), json!(tools));
    Value::Object(body)
}

/// The session's messages as `profile` should receive them. What this same provider and model
/// wrote goes back exactly as it came. Everything else (another server's or model's replies,
/// balaur's own placeholders, logs older than this rule) is cut down to the standard fields, so
/// one server's private data never reaches another, and its tool-call ids are re-issued in a
/// form every server accepts. A reasoning field this server has streamed in this session, or
/// the one its profile names, is put on every assistant message, empty if need be: some servers
/// reject a tool loop where an earlier turn lacks it.
pub fn prepare(messages: &[Value], origins: &[Option<Value>], profile: &Profile) -> Vec<Value> {
    let me = profile.origin();
    let own = |i: usize| profile.reasoning != Reasoning::Drop && origins.get(i).is_some_and(|o| o.as_ref() == Some(&me));
    let mut always: Vec<&str> = REASONING
        .into_iter()
        .filter(|f| messages.iter().enumerate().any(|(i, m)| own(i) && m.get(*f).is_some()))
        .collect();
    if let Reasoning::Always(f) = &profile.reasoning {
        if !always.contains(&f.as_str()) {
            always.push(f);
        }
    }
    // Whether the latest assistant message was rewritten: the tool results after it answer
    // its calls, so they follow its new ids.
    let mut rewritten = false;
    messages
        .iter()
        .enumerate()
        .map(|(i, m)| {
            let mut m = m.clone();
            match m["role"].as_str() {
                Some("assistant") => {
                    rewritten = !own(i);
                    if rewritten {
                        m = plain(&m);
                    }
                    for f in &always {
                        if m.get(*f).is_none() {
                            m[*f] = json!("");
                        }
                    }
                }
                Some("tool") if rewritten => {
                    let id = short_id(m["tool_call_id"].as_str().unwrap_or(""));
                    m["tool_call_id"] = json!(id);
                }
                _ => {}
            }
            m
        })
        .collect()
}

/// An assistant message cut down to what every server accepts: text content, and tool calls
/// with only an id, a type and a function.
fn plain(m: &Value) -> Value {
    let text: String = match &m["content"] {
        Value::String(s) => s.clone(),
        Value::Array(parts) => parts.iter().filter(|p| p["type"] == "text").filter_map(|p| p["text"].as_str()).collect(),
        _ => String::new(),
    };
    let calls: Vec<Value> = m["tool_calls"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| {
            let f = &c["function"];
            json!({"id": short_id(c["id"].as_str().unwrap_or("")), "type": "function",
                   "function": {"name": f["name"], "arguments": f["arguments"]}})
        })
        .collect();
    let text = if text.is_empty() && calls.is_empty() { EMPTY.to_string() } else { text };
    let mut out = json!({"role": "assistant", "content": text});
    if !calls.is_empty() {
        out["tool_calls"] = json!(calls);
    }
    out
}

/// A tool-call id of 9 letters and digits, made from `seed`. The same seed always gives the
/// same id, so a rewritten history stays byte-identical from one request to the next, which a
/// server's prompt cache depends on. An id already in that form is kept.
pub fn short_id(seed: &str) -> String {
    if seed.len() == 9 && seed.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return seed.to_string();
    }
    let mut h: u64 = 0xcbf29ce484222325; // FNV-1a, a small well-known hash
    for b in seed.bytes() {
        h = (h ^ b as u64).wrapping_mul(0x100000001b3);
    }
    const DIGITS: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
    (0..9)
        .map(|_| {
            let d = DIGITS[(h % 62) as usize] as char;
            h /= 62;
            d
        })
        .collect()
}

/// POSTs `body` until the server answers 200, retrying what is usually temporary: no answer,
/// 408, 409, 429 and 5xx. It waits as long as the server asks (`retry-after-ms`, or
/// `retry-after` in seconds or as a date), else 2, 4, 8, then 16 s, plus up to a second at
/// random so that clients don't all retry at once. It gives up at once when the server asks
/// for more than two minutes, on a 429 about quota or billing (waiting won't fix those), when a
/// 500 repeats word for word (a fault in the server, not load), and when the server stays
/// silent twice. An error carries the HTTP status (0 when no answer came).
fn post(
    http: &ureq::Agent,
    url: &str,
    headers: &[(&str, String)],
    body: &str,
    idle: u64,
    attempts: u32,
) -> Result<ureq::http::Response<ureq::Body>, (u16, String)> {
    let (mut last_500, mut silences) = (None, 0);
    let attempts = attempts.max(1);
    for attempt in 1..=attempts {
        let mut call = http.post(url).header("content-type", "application/json");
        for (k, v) in headers {
            call = call.header(*k, v);
        }
        let (status, text, asked) = match call.send(body) {
            Ok(res) if res.status() == 200 => return Ok(res),
            Ok(res) => {
                let status = res.status().as_u16();
                let asked = retry_after(res.headers());
                let said = res.into_body().read_to_string().unwrap_or_default();
                (status, format!("{url} answered {status}: {said}"), asked)
            }
            Err(ureq::Error::Timeout(_)) => {
                silences += 1;
                let why = format!(
                    "{url} sent nothing for {idle} s (\"idle_timeout\" in the profile; a server reading a long \
                     prompt on a CPU can need more)"
                );
                (0, why, None)
            }
            Err(e) => (0, format!("could not reach {url}: {e}"), None),
        };
        let wait = asked.unwrap_or((1u64 << attempt) as f64 + jitter());
        let retryable = matches!(status, 0 | 408 | 409 | 429 | 500..=599);
        let quota = status == 429 && asked.is_none() && mentions(&text, &["quota", "billing", "credit"]);
        let repeated = status == 500 && last_500.as_ref() == Some(&text);
        if wait > 120.0 {
            return Err((status, format!("{text}\n(the server asks to wait {wait:.0} s before trying again)")));
        }
        if attempt == attempts || !retryable || quota || repeated || silences > 1 {
            return Err((status, text));
        }
        let head = if status > 0 { format!("{url} answered {status}") } else { text.clone() };
        eprintln!("\n[{head}; retrying in {wait:.1}s]");
        sleep(Duration::from_secs_f64(wait));
        if status == 500 {
            last_500 = Some(text);
        }
    }
    unreachable!()
}

/// How long the server asks to wait, in seconds: `retry-after-ms`, or `retry-after` as seconds
/// (a fraction allowed) or as an HTTP date.
fn retry_after(headers: &ureq::http::HeaderMap) -> Option<f64> {
    let get = |k: &str| headers.get(k).and_then(|v| v.to_str().ok()).map(str::trim);
    let secs = get("retry-after-ms")
        .and_then(|v| v.parse::<f64>().ok())
        .map(|ms| ms / 1000.0)
        .or_else(|| get("retry-after").and_then(|v| v.parse::<f64>().ok().or_else(|| http_date(v).map(|t| t - now()))))?;
    secs.is_finite().then_some(secs.max(0.0))
}

/// Seconds since 1970 for an HTTP date such as "Sun, 06 Nov 1994 08:49:37 GMT".
fn http_date(s: &str) -> Option<f64> {
    let [_, day, month, year, time, "GMT"] = s.split_whitespace().collect::<Vec<_>>()[..] else { return None };
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let m = MONTHS.iter().position(|x| *x == month)? as i64 + 1;
    let (d, y): (i64, i64) = (day.parse().ok()?, year.parse().ok()?);
    let hms: Vec<i64> = time.split(':').map(|x| x.parse().ok()).collect::<Option<_>>()?;
    let [h, min, sec] = hms[..] else { return None };
    // Days since 1970 for a calendar date (Howard Hinnant's days_from_civil).
    let (y, m) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + (153 * m + 2) / 5 + d - 1;
    let days = era * 146097 + doe - 719468;
    Some((days * 86400 + h * 3600 + min * 60 + sec) as f64)
}

fn now() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}

/// Up to a second, different on each call.
fn jitter() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.subsec_micros()).unwrap_or(0) as f64 / 1e6
}

fn mentions(text: &str, words: &[&str]) -> bool {
    let t = text.to_lowercase();
    words.iter().any(|w| t.contains(w))
}

/// Whether an error says the prompt is longer than the model's context window. No server
/// shares a code for it, but they all say so in words.
fn context_full(text: &str) -> bool {
    mentions(text, &["context"]) && mentions(text, &["exceed", "too long", "too large", "maximum", "greater than"])
}

/// One tool call as it streams in.
#[derive(Default)]
struct Call {
    index: Option<u64>,
    id: String,
    name: String,
    arguments: String,
    /// Fields beyond id, type and function, such as a signature the server needs back.
    rest: Map<String, Value>,
}

/// Reads a streamed reply into one assistant message.
pub fn parse_stream<R: Read>(reader: BufReader<R>, on: &mut dyn FnMut(Event)) -> Result<Reply, String> {
    let mut content = json!("");
    // Every other field of the reply, as it arrived: reasoning, in whichever field the server
    // uses, and fields balaur knows nothing about.
    let mut fields = Map::new();
    let mut shown: Option<String> = None; // the reasoning field being shown, if a server sends two
    let mut calls: Vec<Call> = Vec::new();
    let (mut finish, mut usage, mut done) = (String::new(), None, false);
    for line in reader.lines() {
        let line = line.map_err(|e| match e.get_ref().and_then(|i| i.downcast_ref::<ureq::Error>()) {
            Some(ureq::Error::Timeout(_)) => "the server went silent in the middle of the reply (\"idle_timeout\" in the profile)".into(),
            _ => format!("stream broke: {e}"),
        })?;
        let Some(data) = line.strip_prefix("data:").map(str::trim) else { continue };
        if data == "[DONE]" {
            done = true;
            break;
        }
        let chunk: Value = serde_json::from_str(data).map_err(|e| format!("bad chunk {data}: {e}"))?;
        if !chunk["error"].is_null() {
            return Err(format!("stream error: {}", chunk["error"]));
        }
        // Usage can come on any chunk, often a last one with no choices: the last one counts.
        if chunk["usage"].is_object() {
            usage = Some(chunk["usage"].clone());
        }
        let choice = &chunk["choices"][0];
        for (k, v) in choice["delta"].as_object().into_iter().flatten() {
            match k.as_str() {
                "role" => {}
                "content" => add_content(&mut content, v, on),
                "tool_calls" => v.as_array().into_iter().flatten().for_each(|tc| add_call(&mut calls, tc)),
                _ => {
                    if let Some(t) = v.as_str().filter(|t| !t.is_empty() && REASONING.contains(&k.as_str())) {
                        if *shown.get_or_insert_with(|| k.clone()) == *k {
                            on(Event::Thinking(t));
                        }
                    }
                    keep(&mut fields, k, v);
                }
            }
        }
        if let Some(f) = choice["finish_reason"].as_str() {
            finish = f.to_string();
        }
    }

    // A server that leaves out call ids still needs them matched to results: make some up.
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let calls: Vec<Value> = calls
        .into_iter()
        .enumerate()
        .filter(|(_, c)| !(c.name.is_empty() && c.arguments.is_empty() && c.rest.is_empty()))
        .map(|(n, c)| {
            let id = if c.id.is_empty() { short_id(&format!("{stamp}.{n}")) } else { c.id };
            let args = if c.arguments.trim().is_empty() { "{}".to_string() } else { c.arguments };
            let mut call = json!({"id": id, "type": "function", "function": {"name": c.name, "arguments": args}});
            call.as_object_mut().unwrap().extend(c.rest);
            call
        })
        .collect();
    let finish = match finish.as_str() {
        // Some servers end with [DONE] and never say why: the reply is still whole.
        "" if done => if calls.is_empty() { "stop" } else { "tool_calls" },
        "" => return Err("the stream ended before the reply finished".into()),
        "error" => return Err("the server reported an error while generating".into()),
        // Some servers say "stop" even after a tool call.
        "stop" | "tool_calls" | "function_call" => if calls.is_empty() { "stop" } else { "tool_calls" },
        "model_length" => "length",
        // "length", "content_filter", or a reason balaur doesn't know: the reply is incomplete.
        other => other,
    }
    .to_string();

    if content == json!("") && calls.is_empty() {
        on(Event::Text(EMPTY));
        content = json!(EMPTY);
    }
    let mut message = json!({"role": "assistant", "content": content});
    message.as_object_mut().unwrap().extend(fields);
    if !calls.is_empty() {
        message["tool_calls"] = json!(calls);
    }
    Ok(Reply { message, finish, usage })
}

fn add_content(content: &mut Value, v: &Value, on: &mut dyn FnMut(Event)) {
    match v {
        Value::String(t) => {
            on(Event::Text(t));
            if let Value::String(s) = content {
                s.push_str(t);
            } else {
                merge(content, &json!([{"type": "text", "text": t}]));
            }
        }
        // Some servers send content as typed chunks, with reasoning as "thinking" chunks. The
        // list is kept as it came (fragments joined), to go back to that server unchanged.
        Value::Array(parts) => {
            for p in parts {
                match p["type"].as_str() {
                    Some("text") => on(Event::Text(p["text"].as_str().unwrap_or(""))),
                    Some("thinking") => match &p["thinking"] {
                        Value::String(t) => on(Event::Thinking(t)),
                        list => list.as_array().into_iter().flatten().for_each(|t| on(Event::Thinking(t["text"].as_str().unwrap_or("")))),
                    },
                    _ => {}
                }
            }
            if let Value::String(s) = content {
                *content = if s.is_empty() { json!([]) } else { json!([{"type": "text", "text": s}]) };
            }
            merge(content, v);
        }
        _ => {}
    }
}

/// Adds one fragment of a tool call. A call is matched by its `index`. A server that sends no
/// index (some send each call whole) is matched by id, and a fragment with neither id nor name
/// continues the last call.
fn add_call(calls: &mut Vec<Call>, tc: &Value) {
    let id = tc["id"].as_str().filter(|s| !s.is_empty());
    let name = tc["function"]["name"].as_str().filter(|s| !s.is_empty());
    let found = match tc["index"].as_u64() {
        Some(n) => calls.iter().position(|c| c.index == Some(n)),
        None => id
            .and_then(|id| calls.iter().position(|c| c.id == id))
            .or_else(|| if id.is_some() || name.is_some() { None } else { calls.len().checked_sub(1) }),
    };
    let call = match found {
        Some(i) => &mut calls[i],
        None => {
            calls.push(Call { index: tc["index"].as_u64(), ..Default::default() });
            calls.last_mut().unwrap()
        }
    };
    if let (true, Some(id)) = (call.id.is_empty(), id) {
        call.id = id.to_string();
    }
    if let (true, Some(name)) = (call.name.is_empty(), name) {
        call.name = name.to_string();
    }
    match &tc["function"]["arguments"] {
        Value::String(s) => call.arguments.push_str(s),
        // Some servers send the arguments whole, as an object, not as a string.
        args @ Value::Object(_) => call.arguments = args.to_string(),
        _ => {}
    }
    for (k, v) in tc.as_object().into_iter().flatten() {
        if !matches!(k.as_str(), "index" | "id" | "type" | "function") {
            keep(&mut call.rest, k, v);
        }
    }
}

/// Adds a streamed field to what has arrived so far.
fn keep(fields: &mut Map<String, Value>, k: &str, v: &Value) {
    match fields.get_mut(k) {
        Some(old) => merge(old, v),
        None if !v.is_null() => {
            fields.insert(k.to_string(), v.clone());
        }
        None => {}
    }
}

/// Joins a streamed fragment onto what came before, the way streamed fields combine: strings
/// are appended, objects merged key by key, and a list item continues the item with the same
/// `index` or, without one, the last item if it has the same `type`. `index` and `type` are
/// names, so a new value replaces the old. Inside an object, a string equal to the one already
/// there is a server repeating a name (an id, a format) with every fragment, not more text; only
/// `text`, the standard field for text, is always appended to.
fn merge(into: &mut Value, from: &Value) {
    match (into, from) {
        (_, Value::Null) => {}
        (Value::String(a), Value::String(b)) => a.push_str(b),
        (Value::Object(a), Value::Object(b)) => {
            for (k, v) in b {
                match a.get_mut(k) {
                    Some(old) if !old.is_null() && k != "index" && k != "type" => {
                        if k == "text" || !(old.is_string() && old == v) {
                            merge(old, v);
                        }
                    }
                    _ if !v.is_null() => {
                        a.insert(k.clone(), v.clone());
                    }
                    _ => {}
                }
            }
        }
        (Value::Array(a), Value::Array(b)) => {
            for item in b {
                let same = match item.get("index") {
                    Some(i) => a.iter().position(|x| x.get("index") == Some(i)),
                    None => a.len().checked_sub(1).filter(|&l| a[l].get("type").is_some_and(|t| item.get("type") == Some(t))),
                };
                match same {
                    Some(j) => merge(&mut a[j], item),
                    None => a.push(item.clone()),
                }
            }
        }
        (into, from) => *into = from.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::test_profile;

    fn parse(s: &str) -> Reply {
        parse_stream(BufReader::new(s.as_bytes()), &mut |_| {}).unwrap()
    }

    /// Parses `s` and returns the reply and the thinking that was shown.
    fn parse_shown(s: &str) -> (Reply, String) {
        let mut thought = String::new();
        let r = parse_stream(BufReader::new(s.as_bytes()), &mut |e| {
            if let Event::Thinking(t) = e {
                thought.push_str(t)
            }
        })
        .unwrap();
        (r, thought)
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
    fn unknown_fields_are_kept_and_reasoning_shown_once() {
        let s = r#"data: {"choices":[{"delta":{"reasoning_content":"Thi","reasoning":"Thi","reasoning_details":[{"type":"reasoning.text","text":"Thi","format":"f1","index":0}]}}]}
data: {"choices":[{"delta":{"reasoning_content":"nk.","reasoning":"nk.","reasoning_details":[{"type":"reasoning.text","text":"nk.","format":"f1","index":0}]}}]}
data: {"choices":[{"delta":{"tool_calls":[{"index":0,"id":"c1","function":{"name":"sh","arguments":"{}"},"extra_content":{"google":{"thought_signature":"sig"}}}]}}]}
data: {"choices":[{"delta":{},"finish_reason":"tool_calls"}],"usage":null}
data: {"choices":[],"usage":{"prompt_tokens":10,"completion_tokens":2}}
data: [DONE]
"#;
        let (r, thought) = parse_shown(s);
        assert_eq!(thought, "Think.", "the same reasoning in two fields is shown once");
        assert_eq!((r.message["reasoning_content"].as_str(), r.message["reasoning"].as_str()), (Some("Think."), Some("Think.")));
        assert_eq!(r.message["reasoning_details"], json!([{"type":"reasoning.text","text":"Think.","format":"f1","index":0}]));
        assert_eq!(r.message["tool_calls"][0]["extra_content"]["google"]["thought_signature"], "sig");
        assert_eq!(r.usage.unwrap()["prompt_tokens"], 10);
    }

    #[test]
    fn content_chunks_are_kept_joined() {
        let s = r#"data: {"choices":[{"delta":{"content":[{"type":"thinking","thinking":[{"type":"text","text":"pl"}]}]}}]}
data: {"choices":[{"delta":{"content":[{"type":"thinking","thinking":[{"type":"text","text":"an"}]}]}}]}
data: {"choices":[{"delta":{"content":"Do"}}]}
data: {"choices":[{"delta":{"content":"ne."},"finish_reason":"stop"}]}
"#;
        let (r, thought) = parse_shown(s);
        assert_eq!(thought, "plan");
        assert_eq!(
            r.message["content"],
            json!([{"type":"thinking","thinking":[{"type":"text","text":"plan"}]},{"type":"text","text":"Done."}])
        );
    }

    #[test]
    fn whole_calls_without_index_and_missing_ids() {
        let s = r#"data: {"choices":[{"delta":{"tool_calls":[{"id":"D681PevKs","function":{"name":"sh","arguments":{"command":"uname"}}},{"function":{"name":"skill","arguments":""}}]}}]}
data: {"choices":[{"delta":{"tool_calls":[{"id":"second","function":{"name":"sh","arguments":"{\"command\":"}}]}}]}
data: {"choices":[{"delta":{"tool_calls":[{"function":{"arguments":"\"pwd\"}"}}]},"finish_reason":"stop"}]}
data: [DONE]
"#;
        let r = parse(s);
        assert_eq!(r.finish, "tool_calls", "a call means tool_calls, whatever the server said");
        let calls = r.message["tool_calls"].as_array().unwrap();
        assert_eq!(calls.len(), 3);
        assert_eq!(calls[0]["function"]["arguments"], r#"{"command":"uname"}"#);
        assert_eq!(calls[1]["id"].as_str().unwrap().len(), 9, "a made-up id");
        assert_eq!(calls[1]["function"]["arguments"], "{}");
        assert_eq!((calls[2]["id"].as_str(), calls[2]["function"]["arguments"].as_str()), (Some("second"), Some(r#"{"command":"pwd"}"#)));
    }

    #[test]
    fn how_a_stream_ends() {
        let text = r#"data: {"choices":[{"delta":{"content":"x"}}]}"#;
        assert!(parse_stream(BufReader::new(text.as_bytes()), &mut |_| {}).is_err(), "no finish and no [DONE]");
        assert_eq!(parse(&format!("{text}\ndata: [DONE]\n")).finish, "stop", "[DONE] without a finish");
        let odd = r#"data: {"choices":[{"delta":{"content":"x"},"finish_reason":"insufficient_system_resource"}]}"#;
        assert_eq!(parse(odd).finish, "insufficient_system_resource");
        let empty = parse(r#"data: {"choices":[{"delta":{},"finish_reason":"stop"}]}"#);
        assert_eq!(empty.message["content"], EMPTY);
        let error = "data: {\"choices\":[{\"delta\":{\"content\":\"x\"}}]}\ndata: {\"error\":{\"message\":\"overloaded\"}}\n";
        assert!(parse_stream(BufReader::new(error.as_bytes()), &mut |_| {}).is_err());
    }

    #[test]
    fn body_shape_and_extra_fields() {
        let mut profile = test_profile("t", "m");
        profile.extra = serde_json::from_str(r#"{"max_tokens": 100, "stream": false}"#).unwrap();
        let tools = vec![json!({"name": "sh", "description": "d", "parameters": {"type": "object"}})];
        let messages = vec![json!({"role": "user", "content": "hi"})];
        let b = body(&profile, "S", &tools, &messages);
        assert_eq!((b["stream"].as_bool(), b["max_tokens"].as_u64()), (Some(true), Some(100)));
        assert_eq!(b["stream_options"]["include_usage"], true);
        assert_eq!(b["messages"][0], json!({"role": "system", "content": "S"}));
        assert_eq!(b["messages"][1]["content"], "hi");
        assert_eq!(b["tools"][0]["function"]["parameters"]["type"], "object");
        profile.usage = false;
        assert!(body(&profile, "S", &tools, &messages).get("stream_options").is_none());
    }

    #[test]
    fn each_server_gets_its_own_data_back_and_nobody_elses() {
        let a = test_profile("a", "m1");
        let reply = json!({"role": "assistant", "content": "", "reasoning_content": "r",
            "tool_calls": [{"id": "call_odd_id", "type": "function", "function": {"name": "sh", "arguments": "{}"}, "sig": "s"}]});
        let messages = vec![
            json!({"role": "user", "content": "go"}),
            reply.clone(),
            json!({"role": "tool", "tool_call_id": "call_odd_id", "content": "ok"}),
            json!({"role": "assistant", "content": "done"}),
        ];
        let origins = vec![None, Some(a.origin()), None, Some(a.origin())];

        let same = prepare(&messages, &origins, &a);
        assert_eq!(same[1], reply, "the server that wrote it gets it back unchanged");
        assert_eq!(same[3]["reasoning_content"], "", "a reasoning field it streamed once is on every turn");

        let other = prepare(&messages, &origins, &test_profile("b", "m2"));
        let id = other[1]["tool_calls"][0]["id"].as_str().unwrap();
        assert_eq!(other[1], json!({"role": "assistant", "content": "",
            "tool_calls": [{"id": id, "type": "function", "function": {"name": "sh", "arguments": "{}"}}]}));
        assert_eq!((id.len(), other[2]["tool_call_id"].as_str()), (9, Some(id)), "the result follows its call's new id");
        assert_eq!(other[3], json!({"role": "assistant", "content": "done"}));
        assert_eq!(prepare(&messages, &origins, &test_profile("b", "m2")), other, "the same every time, for prompt caches");

        let mut drop = test_profile("a", "m1");
        drop.reasoning = Reasoning::Drop;
        assert!(prepare(&messages, &origins, &drop)[1].get("reasoning_content").is_none());
        let mut always = test_profile("c", "m3");
        always.reasoning = Reasoning::Always("reasoning_content".into());
        let c = prepare(&messages, &origins, &always);
        assert_eq!((c[1]["reasoning_content"].as_str(), c[3]["reasoning_content"].as_str()), (Some(""), Some("")));
    }

    #[test]
    fn short_ids_and_retry_dates() {
        assert_eq!(short_id("D681PevKs"), "D681PevKs");
        assert_eq!(short_id("call_1"), short_id("call_1"));
        assert_ne!(short_id("call_1"), short_id("call_2"));
        assert!(short_id("").bytes().all(|b| b.is_ascii_alphanumeric()));
        assert_eq!(http_date("Thu, 01 Jan 1970 00:00:00 GMT"), Some(0.0));
        assert_eq!(http_date("Sun, 06 Nov 1994 08:49:37 GMT"), Some(784111777.0));
        assert_eq!(http_date("soon"), None);
        assert!(context_full("the request exceeds the available context size"));
        assert!(context_full("This model's maximum context length is 32768 tokens"));
        assert!(!context_full("invalid tool schema"));
    }
}
