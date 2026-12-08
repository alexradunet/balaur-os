//! Where the model comes from. balaur speaks one wire protocol, OpenAI-style Chat Completions
//! (chat.rs), which hosted services and self-hosted servers (llama.cpp, vLLM, Ollama) share.
//! A provider is only a profile: a base URL, a model, and where its key is. Nothing about any
//! one company is built in. The first-run setup (setup.rs) writes the first profile.
//!
//!   ~/.config/balaur/providers/<name>.json   {"base_url": "...", "model": "...", and optional
//!                                             fields: see FIELDS and skills/providers.md}
//!   ~/.config/balaur/keys/<name>              the API key, if the server needs one (mode 600)
//!   ~/.config/balaur/provider                 the default provider's name, when there are several

use serde_json::{json, Map, Value};
use std::io::Write;

/// Every field a provider file may have. Anything else is reported, so that a typo is noticed.
const FIELDS: [&str; 10] =
    ["base_url", "model", "key_env", "extra", "about", "headers", "context_window", "idle_timeout", "usage", "reasoning"];

/// What happens to a model's reasoning when the history is sent back (chat::prepare).
#[derive(Clone, PartialEq)]
pub enum Reasoning {
    /// The default: each reply goes back to the server that wrote it as it came, reasoning
    /// included.
    Keep,
    /// Every reply goes back with the standard fields only, as if another server had written it.
    Drop,
    /// This field is also put on every assistant message, empty if need be, for a server that
    /// wants it on every earlier turn, even turns another server wrote.
    Always(String),
}

/// A resolved provider. It deliberately has no Debug: printing one would print the key.
#[derive(Clone)]
pub struct Profile {
    pub name: String,
    pub base_url: String,
    pub model: String,
    /// None for a server that needs no key, such as one on your own network.
    pub key: Option<String>,
    /// Where the key is read from when `key_env` doesn't give one; named in error messages.
    pub key_file: String,
    /// Fields added to every request body: `max_tokens`, `temperature`, a server's own switches.
    pub extra: Map<String, Value>,
    /// HTTP headers added to every request.
    pub headers: Vec<(String, String)>,
    /// How many tokens the model can read at once, if the person wrote it down; shown with usage.
    pub context_window: Option<u64>,
    /// Seconds of silence from the server before balaur gives up on a request (default 300).
    pub idle_timeout: u64,
    /// Whether to ask the server for token counts (`stream_options`); a few servers reject it.
    pub usage: bool,
    pub reasoning: Reasoning,
}

impl Profile {
    /// A profile with every optional field at its default.
    pub fn basic(name: &str, base_url: &str, model: &str, key: Option<String>, config: &str) -> Profile {
        Profile {
            name: name.into(),
            base_url: base_url.trim_end_matches('/').into(),
            model: model.into(),
            key,
            key_file: format!("{config}/keys/{name}"),
            extra: Map::new(),
            headers: Vec::new(),
            context_window: None,
            idle_timeout: 300,
            usage: true,
            reasoning: Reasoning::Keep,
        }
    }

    /// Who wrote a reply: logged before it, so that its server-specific fields go back only
    /// to the same provider and model.
    pub fn origin(&self) -> Value {
        json!({"provider": self.name, "model": self.model})
    }
}

/// Every profile in `<config>/providers/`, named after its file, in name order.
pub fn profiles(config: &str) -> Vec<(String, Value)> {
    let mut files: Vec<_> = std::fs::read_dir(format!("{config}/providers"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    files.sort();
    files
        .into_iter()
        .filter_map(|path| {
            let name = path.file_stem()?.to_string_lossy().into_owned();
            match std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) {
                Some(v) if v.is_object() => Some((name, v)),
                _ => {
                    eprintln!("[provider file {} is not a JSON object; skipped]", path.display());
                    None
                }
            }
        })
        .collect()
}

/// What to do when no provider exists yet.
pub fn setup_help(config: &str) -> String {
    format!(
        "no model provider yet. Run `balaur --setup` on the console: it asks for a server's URL,
API key and model, and tests them. Or describe one in {config}/providers/<name>.json
yourself, for example:

  {{\"base_url\": \"http://127.0.0.1:9931/v1\", \"model\": \"the-model-name\"}}

If the server needs an API key, put it in {config}/keys/<name> yourself:

  mkdir -p {config}/keys && (umask 077; cat > {config}/keys/<name>)   # paste, Enter, Ctrl+D"
    )
}

/// Writes a provider file, and its key with only its owner allowed to read it.
pub fn save(config: &str, name: &str, profile: &Value, key: Option<&str>) -> Result<(), String> {
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
    let err = |e: std::io::Error| e.to_string();
    std::fs::create_dir_all(format!("{config}/providers")).map_err(err)?;
    let text = serde_json::to_string_pretty(profile).map_err(|e| e.to_string())? + "\n";
    std::fs::write(format!("{config}/providers/{name}.json"), text).map_err(err)?;
    if let Some(key) = key {
        std::fs::DirBuilder::new().recursive(true).mode(0o700).create(format!("{config}/keys")).map_err(err)?;
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(format!("{config}/keys/{name}"))
            .map_err(err)?;
        f.write_all(format!("{key}\n").as_bytes()).map_err(err)?;
    }
    Ok(())
}

/// The provider to use: `arg` (from --provider), else BALAUR_PROVIDER, else the name written
/// in `<config>/provider`, else the only profile there is.
pub fn choose(arg: Option<String>, config: &str) -> Result<String, String> {
    let named = arg
        .or_else(|| std::env::var("BALAUR_PROVIDER").ok())
        .or_else(|| std::fs::read_to_string(format!("{config}/provider")).ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    if let Some(name) = named {
        return Ok(name);
    }
    let all = profiles(config);
    match all.as_slice() {
        [] => Err(setup_help(config)),
        [(name, _)] => Ok(name.clone()),
        _ => {
            let names: Vec<&str> = all.iter().map(|(n, _)| n.as_str()).collect();
            Err(format!(
                "there are several providers ({}): choose one with --provider NAME, or write its name in {config}/provider",
                names.join(", ")
            ))
        }
    }
}

/// Resolves the named profile. BALAUR_BASE_URL and BALAUR_MODEL override its fields; the key
/// comes from the variable named by `key_env`, else from `<config>/keys/<name>`.
pub fn profile(name: &str, config: &str) -> Result<Profile, String> {
    let all = profiles(config);
    let Some((_, p)) = all.iter().find(|(n, _)| n == name) else {
        return Err(format!("no provider named {name}: there is no {config}/providers/{name}.json"));
    };
    let field = |k: &str, env: &str| -> Option<String> {
        std::env::var(env).ok().filter(|v| !v.is_empty()).or_else(|| p[k].as_str().map(str::to_string))
    };
    let file = format!("{config}/providers/{name}.json");
    let base_url = field("base_url", "BALAUR_BASE_URL").ok_or(format!("provider {name} needs \"base_url\" in {file}"))?;
    let model = field("model", "BALAUR_MODEL").ok_or(format!("provider {name} needs \"model\" in {file}"))?;
    let key_file = format!("{config}/keys/{name}");
    let key = p["key_env"]
        .as_str()
        .and_then(|v| std::env::var(v).ok())
        .or_else(|| std::fs::read_to_string(&key_file).ok())
        .map(|k| k.trim().to_string())
        .filter(|k| !k.is_empty());

    for k in p.as_object().into_iter().flatten().map(|(k, _)| k).filter(|k| !FIELDS.contains(&k.as_str())) {
        eprintln!("[provider {name}: unknown field \"{k}\" ignored; fields for the request body go in \"extra\"]");
    }
    let bad = |k: &str, what: &str| format!("provider {name}: \"{k}\" should be {what}, in {file}");
    let number = |k: &str| match &p[k] {
        Value::Null => Ok(None),
        v => v.as_u64().filter(|n| *n > 0).map(Some).ok_or_else(|| bad(k, "a whole number above 0")),
    };
    let headers = match &p["headers"] {
        Value::Null => Vec::new(),
        Value::Object(h) => h
            .iter()
            .map(|(k, v)| v.as_str().map(|v| (k.clone(), v.to_string())))
            .collect::<Option<_>>()
            .ok_or_else(|| bad("headers", "an object of strings"))?,
        _ => return Err(bad("headers", "an object of strings")),
    };
    let extra = match &p["extra"] {
        Value::Null => Map::new(),
        Value::Object(e) => e.clone(),
        _ => return Err(bad("extra", "an object")),
    };
    let usage = match &p["usage"] {
        Value::Null => true,
        Value::Bool(b) => *b,
        _ => return Err(bad("usage", "true or false")),
    };
    let reasoning = match &p["reasoning"] {
        Value::Null => Reasoning::Keep,
        Value::String(r) if r == "keep" => Reasoning::Keep,
        Value::String(r) if r == "drop" => Reasoning::Drop,
        Value::String(r) if !r.is_empty() => Reasoning::Always(r.clone()),
        _ => return Err(bad("reasoning", "\"keep\", \"drop\" or the name of a field")),
    };
    Ok(Profile {
        name: name.to_string(),
        base_url: base_url.trim_end_matches('/').to_string(),
        model,
        key,
        key_file,
        extra,
        headers,
        context_window: number("context_window")?,
        idle_timeout: number("idle_timeout")?.unwrap_or(300),
        usage,
        reasoning,
    })
}

/// A profile for tests: a server on this machine, no key, every option at its default.
#[cfg(test)]
pub fn test_profile(name: &str, model: &str) -> Profile {
    Profile::basic(name, "http://127.0.0.1:9931/v1", model, None, "")
}

/// For `balaur --providers`: every profile and whether it is ready.
pub fn describe(config: &str) -> String {
    let all = profiles(config);
    if all.is_empty() {
        return setup_help(config) + "\n";
    }
    let mut out = format!(
        "Providers in {config}/providers (choose with --provider NAME, BALAUR_PROVIDER, or a name in {config}/provider):\n"
    );
    for (name, p) in all {
        let state = match profile(&name, config) {
            Ok(pr) => {
                let key = if pr.key.is_some() { "with a key" } else { "no key" };
                format!("{} at {}, {key}", pr.model, pr.base_url)
            }
            Err(e) => format!("not ready: {e}"),
        };
        let about = p["about"].as_str().map(|a| format!("  ({a})")).unwrap_or_default();
        out.push_str(&format!("  {name}{about}\n      {state}\n"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profiles_come_only_from_files() {
        let dir = std::env::temp_dir().join(format!("balaur-prov-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let config = dir.to_str().unwrap().to_string();
        assert!(choose(None, &config).err().unwrap().contains("no model provider yet"));

        std::fs::create_dir_all(dir.join("providers")).unwrap();
        std::fs::create_dir_all(dir.join("keys")).unwrap();
        std::fs::write(dir.join("providers/home.json"), r#"{"base_url":"http://10.0.0.5:8080/v1/","model":"qwen"}"#).unwrap();
        assert_eq!(choose(None, &config).unwrap(), "home", "the only profile is the default");
        let home = profile("home", &config).unwrap();
        assert_eq!((home.base_url.as_str(), home.key.is_none()), ("http://10.0.0.5:8080/v1", true));

        std::fs::write(
            dir.join("providers/hosted.json"),
            r#"{"base_url":"https://example.net/v1","model":"m","extra":{"max_tokens":4096}}"#,
        )
        .unwrap();
        std::fs::write(dir.join("keys/hosted"), "sk-test\n").unwrap();
        assert!(choose(None, &config).err().unwrap().contains("several providers"));
        assert_eq!(choose(Some("hosted".into()), &config).unwrap(), "hosted");
        let hosted = profile("hosted", &config).unwrap();
        assert_eq!((hosted.key.as_deref(), hosted.extra["max_tokens"].as_u64()), (Some("sk-test"), Some(4096)));

        std::fs::write(
            dir.join("providers/tuned.json"),
            r#"{"base_url":"http://x/v1","model":"m","headers":{"x-org":"7"},"idle_timeout":900,"usage":false,"reasoning":"reasoning_content","context_window":32768}"#,
        )
        .unwrap();
        let tuned = profile("tuned", &config).unwrap();
        assert_eq!((tuned.headers[0].1.as_str(), tuned.idle_timeout, tuned.usage), ("7", 900, false));
        assert!(tuned.reasoning == Reasoning::Always("reasoning_content".into()) && tuned.context_window == Some(32768));
        assert_eq!((home.idle_timeout, home.usage, home.reasoning == Reasoning::Keep), (300, true, true), "the defaults");

        save(&config, "saved", &json!({"base_url": "https://example.org/v1", "model": "m"}), Some("sk-x")).unwrap();
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(dir.join("keys/saved")).unwrap().permissions().mode();
        assert_eq!((mode & 0o777, profile("saved", &config).unwrap().key.as_deref()), (0o600, Some("sk-x")));

        std::fs::write(dir.join("providers/broken.json"), r#"{"model":"m"}"#).unwrap();
        assert!(profile("broken", &config).err().unwrap().contains("base_url"));
        std::fs::write(dir.join("providers/typed.json"), r#"{"base_url":"http://x/v1","model":"m","idle_timeout":"5m"}"#).unwrap();
        assert!(profile("typed", &config).err().unwrap().contains("whole number"));
        assert!(profile("nope", &config).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
