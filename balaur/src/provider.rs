//! Where the model comes from. balaur speaks one wire protocol, OpenAI-style Chat Completions
//! (chat.rs), which hosted services and self-hosted servers (llama.cpp, vLLM, Ollama) share.
//! A provider is only a profile the person writes: a base URL, a model, and where its key is.
//! Nothing about any one company is built in.
//!
//!   ~/.config/balaur/providers/<name>.json   {"base_url": "...", "model": "...",
//!                                             "key_env": "...", "extra": {...}, "about": "..."}
//!   ~/.config/balaur/keys/<name>              the API key, if the server needs one (mode 600)
//!   ~/.config/balaur/provider                 the default provider's name, when there are several

use serde_json::{Map, Value};

/// A resolved provider. It deliberately has no Debug: printing one would print the key.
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
        "no model provider yet. balaur talks to any server that speaks OpenAI-style Chat Completions.
Describe one in {config}/providers/<name>.json, for example:

  {{\"base_url\": \"http://192.168.1.20:8080/v1\", \"model\": \"the-model-name\"}}

If the server needs an API key, put it in {config}/keys/<name> yourself:

  mkdir -p {config}/keys && (umask 077; cat > {config}/keys/<name>)   # paste, Enter, Ctrl+D"
    )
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
    Ok(Profile {
        name: name.to_string(),
        base_url: base_url.trim_end_matches('/').to_string(),
        model,
        key,
        key_file,
        extra: p["extra"].as_object().cloned().unwrap_or_default(),
    })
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

        std::fs::write(dir.join("providers/broken.json"), r#"{"model":"m"}"#).unwrap();
        assert!(profile("broken", &config).err().unwrap().contains("base_url"));
        assert!(profile("nope", &config).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
