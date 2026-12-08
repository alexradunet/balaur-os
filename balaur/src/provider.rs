//! The seam between balaur and a model. balaur speaks two wire protocols: Anthropic Messages
//! and OpenAI-style Chat Completions (Mistral, and most self-hosted servers: vLLM, llama.cpp,
//! Ollama). A *provider* is just a profile: which protocol, which URL, which model, where the
//! key comes from. Adding one means writing a small JSON file, never changing this code.
//!
//! Everything balaur keeps (session log, tool definitions, messages) is in the Anthropic
//! Messages shape; each protocol module translates to and from it.

use serde_json::Value;
use std::thread::sleep;
use std::time::Duration;

pub struct Request<'a> {
    /// Frozen for the whole session, so the prompt cache keeps working.
    pub system: &'a str,
    /// Tool definitions as sent at the session's start: `{name, description, input_schema}`.
    /// Tools added later travel as `tool_addition` system messages inside `messages`.
    pub tools: &'a [Value],
    pub messages: &'a [Value],
}

/// What the person sees while a reply streams in.
pub enum Event<'a> {
    Text(&'a str),
    Thinking(&'a str),
}

pub struct Reply {
    /// Every content block exactly as the model sent it (thinking blocks included):
    /// it goes back unchanged in the next request.
    pub content: Vec<Value>,
    pub stop_reason: String,
    /// tool_use ids whose input arrived as invalid JSON (eager input streaming).
    pub invalid_input: Vec<(String, String)>,
}

pub trait Provider {
    fn send(&self, req: &Request, on: &mut dyn FnMut(Event)) -> Result<Reply, String>;
}

/// A provider profile. Built-in ones are below; a file `~/.config/balaur/providers/<name>.json`
/// with the same fields adds a provider or changes a built-in one.
pub struct Profile {
    pub name: String,
    /// "anthropic" or "openai".
    pub protocol: String,
    pub base_url: String,
    pub model: String,
    pub key: Option<String>,
}

const BUILT_IN: &str = r#"{
  "anthropic": {"protocol": "anthropic", "base_url": "https://api.anthropic.com/v1",
                "model": "claude-opus-5-5", "key_env": "ANTHROPIC_API_KEY", "key_required": true,
                "about": "Anthropic's Claude models"},
  "mistral": {"protocol": "openai", "base_url": "https://api.mistral.ai/v1",
              "model": "mistral-medium-latest", "key_env": "MISTRAL_API_KEY", "key_required": true,
              "about": "Mistral's models with a Studio (pay-as-you-go) API key"},
  "mistral-vibe": {"protocol": "openai", "base_url": "https://api.mistral.ai/v1",
                   "model": "mistral-medium-latest", "key_env": "MISTRAL_VIBE_API_KEY", "key_required": true,
                   "about": "Mistral's models with a Vibe key (rate-limited per user)"},
  "openai-compatible": {"protocol": "openai",
                        "about": "any OpenAI-style server: vLLM, llama.cpp, Ollama, LiteLLM, OpenRouter"},
  "anthropic-compatible": {"protocol": "anthropic",
                           "about": "any server speaking Anthropic's Messages API"}
}"#;

/// Every profile: built-in ones, then files in `dir` (a file with a built-in's name changes it).
pub fn profiles(dir: &str) -> Vec<(String, Value)> {
    let mut all: Vec<(String, Value)> = match serde_json::from_str::<Value>(BUILT_IN) {
        Ok(Value::Object(m)) => m.into_iter().collect(),
        _ => Vec::new(),
    };
    let mut files: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect();
    files.sort();
    for path in files.into_iter().filter(|p| p.extension().is_some_and(|x| x == "json")) {
        let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let Some(file) = std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else {
            eprintln!("[provider file {} is not valid JSON]", path.display());
            continue;
        };
        match all.iter_mut().find(|(n, _)| *n == name) {
            Some((_, base)) => {
                if let (Some(b), Some(f)) = (base.as_object_mut(), file.as_object()) {
                    b.extend(f.clone());
                }
            }
            None => all.push((name, file)),
        }
    }
    all
}

/// Resolves the named profile. BALAUR_MODEL and BALAUR_BASE_URL override it; the key comes
/// from the profile's `key_env` variable, else from `<config>/keys/<name>` (mode 600).
pub fn profile(name: &str, config: &str) -> Result<Profile, String> {
    let all = profiles(&format!("{config}/providers"));
    let Some((_, p)) = all.iter().find(|(n, _)| n == name) else {
        let names: Vec<&str> = all.iter().map(|(n, _)| n.as_str()).collect();
        return Err(format!("no provider named {name}; known: {}", names.join(", ")));
    };
    let field = |k: &str, env: &str| -> Option<String> {
        std::env::var(env).ok().filter(|v| !v.is_empty()).or_else(|| p[k].as_str().map(str::to_string))
    };
    let protocol = p["protocol"].as_str().unwrap_or("").to_string();
    if protocol != "anthropic" && protocol != "openai" {
        return Err(format!("provider {name}: protocol must be \"anthropic\" or \"openai\""));
    }
    let base_url = field("base_url", "BALAUR_BASE_URL").ok_or(format!(
        "provider {name} needs a base_url: set it in {config}/providers/{name}.json (see `balaur --providers`)"
    ))?;
    let model = field("model", "BALAUR_MODEL")
        .ok_or(format!("provider {name} needs a model: set it in {config}/providers/{name}.json"))?;
    let key_file = format!("{config}/keys/{name}");
    let key = p["key_env"]
        .as_str()
        .and_then(|v| std::env::var(v).ok())
        .or_else(|| std::fs::read_to_string(&key_file).ok())
        .map(|k| k.trim().to_string())
        .filter(|k| !k.is_empty());
    if key.is_none() && p["key_required"] == true {
        let env = p["key_env"].as_str().map(|v| format!("set {v} or ")).unwrap_or_default();
        return Err(format!("provider {name} needs an API key: {env}put it in {key_file} (mode 600)"));
    }
    Ok(Profile { name: name.to_string(), protocol, base_url: base_url.trim_end_matches('/').to_string(), model, key })
}

/// For `balaur --providers`: what exists and whether it is ready to use.
pub fn describe(config: &str) -> String {
    let mut out = String::from("Providers (choose with --provider NAME, BALAUR_PROVIDER, or a name in ~/.config/balaur/provider):\n");
    for (name, p) in profiles(&format!("{config}/providers")) {
        let state = match profile(&name, config) {
            Ok(pr) => format!("ready: {} at {}", pr.model, pr.base_url),
            Err(e) => format!("not ready: {e}"),
        };
        out.push_str(&format!("  {name:<21} {}\n  {:<21} {state}\n", p["about"].as_str().unwrap_or(""), ""));
    }
    out
}

/// Applies the mid-conversation system messages (prompt text, tool_addition, tool_removal)
/// for protocols and servers that don't understand them: their text joins the system prompt,
/// the tool list becomes the current one, and the system messages are dropped.
pub fn flatten(req: &Request) -> (String, Vec<Value>, Vec<Value>) {
    let mut system = req.system.to_string();
    let mut tools = req.tools.to_vec();
    let mut messages = Vec::new();
    for m in req.messages {
        if m["role"] != "system" {
            messages.push(m.clone());
            continue;
        }
        for b in m["content"].as_array().into_iter().flatten() {
            match b["type"].as_str() {
                Some("text") => {
                    system.push_str("\n\n");
                    system.push_str(b["text"].as_str().unwrap_or(""));
                }
                Some("tool_addition") => {
                    let def = b["tool"]["definition"].clone();
                    tools.retain(|t| t["name"] != def["name"]);
                    tools.push(def);
                }
                Some("tool_removal") => tools.retain(|t| t["name"] != b["tool"]["name"]),
                _ => {}
            }
        }
    }
    (system, tools, messages)
}

/// POSTs `body` and returns the response once it is a 200, retrying rate limits (429),
/// server errors (5xx, 529) and network failures with growing waits.
pub fn post(http: &ureq::Agent, url: &str, headers: &[(&str, String)], body: &str) -> Result<ureq::http::Response<ureq::Body>, String> {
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
            Err(e) => return Err(format!("network error talking to {url}: {e}")),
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
        return Err(format!("{url} answered {status}: {text}"));
    }
    unreachable!()
}

pub fn http_agent() -> ureq::Agent {
    ureq::Agent::config_builder().http_status_as_error(false).build().into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn flatten_applies_tool_changes_and_prompt_text() {
        let tools = vec![json!({"name": "sh"}), json!({"name": "old"})];
        let messages = vec![
            json!({"role": "user", "content": "hi"}),
            json!({"role": "system", "content": [
                {"type": "text", "text": "Use new."},
                {"type": "tool_addition", "tool": {"type": "tool_definition", "definition": {"name": "new"}}},
                {"type": "tool_removal", "tool": {"type": "tool_reference", "name": "old"}}]}),
        ];
        let (system, tools, messages) = flatten(&Request { system: "Base.", tools: &tools, messages: &messages });
        assert_eq!(system, "Base.\n\nUse new.");
        assert_eq!(tools.iter().map(|t| t["name"].as_str().unwrap()).collect::<Vec<_>>(), ["sh", "new"]);
        assert_eq!(messages.len(), 1);
    }

    #[test]
    fn profiles_built_in_and_from_files() {
        let dir = std::env::temp_dir().join(format!("balaur-prov-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("providers")).unwrap();
        std::fs::create_dir_all(dir.join("keys")).unwrap();
        std::fs::write(dir.join("providers/home.json"), r#"{"protocol":"openai","base_url":"http://10.0.0.5:8080/v1/","model":"qwen"}"#).unwrap();
        std::fs::write(dir.join("providers/mistral.json"), r#"{"model":"devstral-test"}"#).unwrap();
        std::fs::write(dir.join("keys/mistral"), "sk-test\n").unwrap();
        let config = dir.to_str().unwrap();
        let home = profile("home", config).unwrap();
        assert_eq!((home.base_url.as_str(), home.key.is_none()), ("http://10.0.0.5:8080/v1", true));
        let m = profile("mistral", config).unwrap();
        assert_eq!((m.model.as_str(), m.key.as_deref()), ("devstral-test", Some("sk-test")));
        assert!(profile("openai-compatible", config).err().unwrap().contains("base_url"));
        assert!(profile("nope", config).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
