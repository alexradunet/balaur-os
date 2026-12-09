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
    /// The environment variable the profile names for the key, if any. Commands balaur runs
    /// don't inherit it (tools::HIDDEN_ENV).
    pub key_env: Option<String>,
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
            key_env: None,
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

/// Writes a provider file and its key, each readable only by its owner (a provider's `headers`
/// may hold a secret too). With no key, a key file left by an earlier provider of that name is
/// removed: the files on disk are exactly what was tested.
pub fn save(config: &str, name: &str, profile: &Value, key: Option<&str>) -> Result<(), String> {
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
    let err = |e: std::io::Error| e.to_string();
    let private = |path: String, text: String| -> Result<(), std::io::Error> {
        let mut f = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(path)?;
        // `mode` only counts when the file is new: an older file may be readable by others.
        f.set_permissions(std::fs::Permissions::from_mode(0o600))?;
        f.write_all(text.as_bytes())
    };
    std::fs::create_dir_all(format!("{config}/providers")).map_err(err)?;
    let text = serde_json::to_string_pretty(profile).map_err(|e| e.to_string())? + "\n";
    private(format!("{config}/providers/{name}.json"), text).map_err(err)?;
    let key_file = format!("{config}/keys/{name}");
    match key {
        Some(key) => {
            std::fs::DirBuilder::new().recursive(true).mode(0o700).create(format!("{config}/keys")).map_err(err)?;
            private(key_file, format!("{key}\n")).map_err(err)
        }
        None => match std::fs::remove_file(key_file) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(err(e)),
            _ => Ok(()),
        },
    }
}

/// The key saved for a provider, if there is one.
pub fn saved_key(config: &str, name: &str) -> Option<String> {
    std::fs::read_to_string(format!("{config}/keys/{name}")).ok().map(|k| k.trim().to_string()).filter(|k| !k.is_empty())
}

/// How balaur reads its environment. A parameter, so that the tests don't depend on what
/// happens to be set where they run (balaur runs its own tests through its `sh` tool).
pub type Env<'a> = &'a dyn Fn(&str) -> Option<String>;

pub fn real_env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

/// The provider to use: `arg` (from --provider), else BALAUR_PROVIDER, else the name written
/// in `<config>/provider`, else the only profile in `all` (from `profiles`).
pub fn choose(arg: Option<String>, config: &str, all: &[(String, Value)], env: Env) -> Result<String, String> {
    let named = arg
        .or_else(|| env("BALAUR_PROVIDER"))
        .or_else(|| std::fs::read_to_string(format!("{config}/provider")).ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    if let Some(name) = named {
        return Ok(name);
    }
    match all {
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

/// Resolves the named profile from its file. BALAUR_BASE_URL and BALAUR_MODEL override its
/// fields; the key comes from the variable named by `key_env`, else from `<config>/keys/<name>`.
pub fn profile(name: &str, config: &str, env: Env) -> Result<Profile, String> {
    let file = format!("{config}/providers/{name}.json");
    let p: Value = match std::fs::read_to_string(&file) {
        Err(_) => return Err(format!("no provider named {name}: there is no {file}")),
        Ok(text) => serde_json::from_str(&text).ok().filter(Value::is_object).ok_or(format!("{file} is not a JSON object"))?,
    };
    let field = |k: &str, var: &str| env(var).or_else(|| p[k].as_str().map(str::to_string));
    let base_url = field("base_url", "BALAUR_BASE_URL").ok_or(format!("provider {name} needs \"base_url\" in {file}"))?;
    let model = field("model", "BALAUR_MODEL").ok_or(format!("provider {name} needs \"model\" in {file}"))?;
    let key_env = p["key_env"].as_str().map(str::to_string);
    let key = key_env.as_deref().and_then(env).map(|k| k.trim().to_string()).or_else(|| saved_key(config, name));

    for k in p.as_object().into_iter().flatten().map(|(k, _)| k).filter(|k| !FIELDS.contains(&k.as_str())) {
        eprintln!("[provider {name}: unknown field \"{k}\" ignored; fields for the request body go in \"extra\"]");
    }
    let bad = |k: &str, what: &str| format!("provider {name}: \"{k}\" should be {what}, in {file}");
    let number = |k: &str| match &p[k] {
        Value::Null => Ok(None),
        v => v.as_u64().filter(|n| *n > 0).map(Some).ok_or_else(|| bad(k, "a whole number above 0")),
    };
    // Every optional field starts at its default (Profile::basic) and is replaced if written.
    let mut out = Profile::basic(name, &base_url, &model, key, config);
    out.key_env = key_env;
    out.context_window = number("context_window")?;
    out.idle_timeout = number("idle_timeout")?.unwrap_or(out.idle_timeout);
    match &p["headers"] {
        Value::Null => {}
        Value::Object(h) => {
            out.headers = h
                .iter()
                .map(|(k, v)| v.as_str().map(|v| (k.clone(), v.to_string())))
                .collect::<Option<_>>()
                .ok_or_else(|| bad("headers", "an object of strings"))?
        }
        _ => return Err(bad("headers", "an object of strings")),
    }
    match &p["extra"] {
        Value::Null => {}
        Value::Object(e) => out.extra = e.clone(),
        _ => return Err(bad("extra", "an object")),
    }
    match &p["usage"] {
        Value::Null => {}
        Value::Bool(b) => out.usage = *b,
        _ => return Err(bad("usage", "true or false")),
    }
    out.reasoning = match &p["reasoning"] {
        Value::Null => Reasoning::Keep,
        Value::String(r) if r == "keep" => Reasoning::Keep,
        Value::String(r) if r == "drop" => Reasoning::Drop,
        Value::String(r) if !r.is_empty() => Reasoning::Always(r.clone()),
        _ => return Err(bad("reasoning", "\"keep\", \"drop\" or the name of a field")),
    };
    Ok(out)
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
        let state = match profile(&name, config, &real_env) {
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
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;

    /// An empty config folder for one test, and its path as text.
    fn config(test: &str) -> (PathBuf, String) {
        let dir = std::env::temp_dir().join(format!("balaur-prov-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("providers")).unwrap();
        (dir.clone(), dir.to_str().unwrap().to_string())
    }

    /// An environment with nothing set: the tests' answers come from the files alone.
    fn none(_: &str) -> Option<String> {
        None
    }

    #[test]
    fn the_provider_is_chosen_by_argument_environment_file_or_being_alone() {
        let (dir, config) = config("choose");
        let choose_in = |arg: Option<&str>, env: Env| choose(arg.map(String::from), &config, &profiles(&config), env);
        assert!(choose_in(None, &none).err().unwrap().contains("no model provider yet"));
        std::fs::write(dir.join("providers/home.json"), r#"{"base_url":"http://10.0.0.5:8080/v1/","model":"qwen"}"#).unwrap();
        assert_eq!(choose_in(None, &none).unwrap(), "home", "the only profile is the default");
        std::fs::write(dir.join("providers/hosted.json"), r#"{"base_url":"https://example.net/v1","model":"m"}"#).unwrap();
        assert!(choose_in(None, &none).err().unwrap().contains("several providers"));
        std::fs::write(dir.join("provider"), "home\n").unwrap();
        assert_eq!(choose_in(None, &none).unwrap(), "home", "the name in the file");
        assert_eq!(choose_in(None, &|k| (k == "BALAUR_PROVIDER").then(|| "hosted".into())).unwrap(), "hosted");
        assert_eq!(choose_in(Some("other"), &|_| Some("hosted".into())).unwrap(), "other", "the argument wins");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_profile_is_its_file_with_defaults_for_the_rest() {
        let (dir, config) = config("fields");
        std::fs::write(dir.join("providers/home.json"), r#"{"base_url":"http://10.0.0.5:8080/v1/","model":"qwen"}"#).unwrap();
        let home = profile("home", &config, &none).unwrap();
        assert_eq!((home.base_url.as_str(), home.key.is_none()), ("http://10.0.0.5:8080/v1", true));
        assert_eq!((home.idle_timeout, home.usage, home.reasoning == Reasoning::Keep), (300, true, true), "the defaults");

        std::fs::write(
            dir.join("providers/tuned.json"),
            r#"{"base_url":"http://x/v1","model":"m","headers":{"x-org":"7"},"idle_timeout":900,"usage":false,
                "reasoning":"reasoning_content","context_window":32768,"extra":{"max_tokens":4096},"key_env":"MY_KEY"}"#,
        )
        .unwrap();
        let tuned = profile("tuned", &config, &none).unwrap();
        assert_eq!((tuned.headers[0].1.as_str(), tuned.idle_timeout, tuned.usage), ("7", 900, false));
        assert!(tuned.reasoning == Reasoning::Always("reasoning_content".into()) && tuned.context_window == Some(32768));
        assert_eq!((tuned.extra["max_tokens"].as_u64(), tuned.key.is_none()), (Some(4096), true));

        // The environment overrides the file, and names where the key is.
        let env = |k: &str| match k {
            "BALAUR_MODEL" => Some("other-model".to_string()),
            "MY_KEY" => Some(" sk-env\n".to_string()),
            _ => None,
        };
        let tuned = profile("tuned", &config, &env).unwrap();
        assert_eq!((tuned.model.as_str(), tuned.key.as_deref(), tuned.key_env.as_deref()), ("other-model", Some("sk-env"), Some("MY_KEY")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn mistakes_in_a_profile_are_named() {
        let (dir, config) = config("mistakes");
        std::fs::write(dir.join("providers/broken.json"), r#"{"model":"m"}"#).unwrap();
        assert!(profile("broken", &config, &none).err().unwrap().contains("base_url"));
        std::fs::write(dir.join("providers/typed.json"), r#"{"base_url":"http://x/v1","model":"m","idle_timeout":"5m"}"#).unwrap();
        assert!(profile("typed", &config, &none).err().unwrap().contains("whole number"));
        std::fs::write(dir.join("providers/list.json"), "[1, 2]").unwrap();
        assert!(profile("list", &config, &none).err().unwrap().contains("not a JSON object"));
        assert!(profile("nope", &config, &none).err().unwrap().contains("no provider named nope"));
        assert_eq!(profiles(&config).len(), 2, "the file that is not an object is skipped");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn saved_files_are_private_and_match_what_was_saved() {
        let (dir, config) = config("save");
        let mode = |file: &str| std::fs::metadata(dir.join(file)).unwrap().permissions().mode() & 0o777;
        // A file left readable by everyone is closed when it is saved again.
        std::fs::write(dir.join("providers/saved.json"), "{}").unwrap();
        std::fs::set_permissions(dir.join("providers/saved.json"), std::fs::Permissions::from_mode(0o644)).unwrap();
        save(&config, "saved", &json!({"base_url": "https://example.org/v1", "model": "m"}), Some("sk-x")).unwrap();
        assert_eq!((mode("providers/saved.json"), mode("keys/saved")), (0o600, 0o600));
        assert_eq!(profile("saved", &config, &none).unwrap().key.as_deref(), Some("sk-x"));
        // Saved again without a key: the old key must not be sent to the new server.
        save(&config, "saved", &json!({"base_url": "http://10.0.0.9/v1", "model": "m"}), None).unwrap();
        assert!(profile("saved", &config, &none).unwrap().key.is_none() && !dir.join("keys/saved").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
