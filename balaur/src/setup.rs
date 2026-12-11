//! The first-run setup. With no provider yet, balaur asks on the console for the three things
//! a model server needs: its URL, an API key (if it wants one) and the model. It sends a test
//! prompt and saves the provider only once the test works. When it doesn't, it says what is
//! wrong in plain words and asks again. No server or company is suggested.

use crate::chat::{Client, Error};
use crate::console;
use crate::provider::{self, Profile};
use crate::tools;
use serde_json::json;
use std::io::{self, Write};

/// How setup asks: the question, and whether the answer is a secret (typed with the echo off).
/// None when the input ended or the person pressed Ctrl+C. A parameter, so a test can answer.
pub type Ask<'a> = &'a mut dyn FnMut(&str, bool) -> Option<String>;

/// The questions on the console. The key goes from the keyboard to its file: it never passes
/// through a conversation with the model, though the agent, which runs as the same user, can
/// read that file like any other.
pub fn on_console(question: &str, hidden: bool) -> Option<String> {
    print!("{question}");
    let _ = io::stdout().flush();
    if hidden { console::read_hidden() } else { console::read_line() }
}

/// Asks, tests, saves. Returns the new provider's name.
pub fn run(config: &str, ask: Ask) -> Result<String, String> {
    let stopped = || "setup stopped: no more input".to_string();
    println!("balaur needs a model to talk to: a server that speaks OpenAI-style Chat Completions,");
    println!("hosted or your own (llama.cpp, Ollama, vLLM). Its documentation gives these three.\n");
    let (mut url, mut model, mut key) = (String::new(), String::new(), None::<String>);
    let mut named = String::new(); // the provider name the saved key was last looked up for
    loop {
        url = answer(ask, "Base URL, everything before /chat/completions", &url, "for example http://192.168.1.20:9931/v1")?;
        // People often paste the whole endpoint; the base is what comes before it.
        url = url.trim_end_matches('/').trim_end_matches("/chat/completions").to_string();
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            println!("A URL starts with http:// or https://.\n");
            url.clear();
            continue;
        }
        // The provider is named after the server's address, so asking again for the same
        // server replaces its file. Say so, and start from the key saved for it.
        let name = name_for(&url);
        if name != named && provider::profiles(config).iter().any(|(n, _)| *n == name) {
            println!("A provider for this address is saved already ({name}): these answers replace it.");
            key = key.or_else(|| provider::saved_key(config, &name));
        }
        named = name.clone();
        let question = if key.is_some() {
            "API key, not shown (Enter keeps the one already there, - for none): "
        } else {
            "API key, not shown (Enter if the server needs none): "
        };
        let typed = ask(question, true).ok_or_else(stopped)?;
        match typed.as_str() {
            "" => {}
            "-" => key = None,
            k => key = Some(k.to_string()),
        }
        model = answer(ask, "Model name", &model, "as the server spells it")?;
        if model.is_empty() {
            println!("The server needs a model name.\n");
            continue;
        }
        if key.is_some() && url.starts_with("http://") {
            println!("Note: over http:// the key travels unencrypted. Fine on your own network, not across the internet.");
        }

        let mut profile = Profile::basic(&name, &url, &model, key.clone(), config);
        println!("\nSending a test prompt to {model} at {url} ...");
        let mut result = test(&profile);
        // A few servers reject the request for token counts; balaur can do without it.
        if result.as_ref().is_err_and(|e| e.to_string().contains("stream_options")) {
            profile.usage = false;
            result = test(&profile);
        }
        match result {
            Ok(said) => {
                println!("It works. {said}");
                let mut file = json!({"base_url": url, "model": model});
                if !profile.usage {
                    file["usage"] = json!(false);
                }
                let others = !provider::profiles(config).is_empty();
                provider::save(config, &name, &file, key.as_deref())?;
                // With other providers already there, the new one becomes the default.
                if others {
                    std::fs::write(format!("{config}/provider"), format!("{name}\n")).map_err(|e| e.to_string())?;
                }
                println!("Saved as {config}/providers/{name}.json. balaur --setup changes it.\n");
                return Ok(name);
            }
            Err(e) => {
                println!("\n{}\n", explain(&e, &profile));
                if ask("Change the answers and try again? [Y/n]: ", false).ok_or_else(stopped)?.to_lowercase().starts_with('n') {
                    return Err("no provider saved; balaur --setup tries again".into());
                }
                println!("Enter keeps an answer as it was.\n");
            }
        }
    }
}

/// One short request, shaped like every real one (balaur's tools included, since some servers
/// fail only when tools are sent), tried once so that a mistake shows at once.
fn test(profile: &Profile) -> Result<String, Error> {
    let mut client = Client::new(profile.clone());
    client.attempts = 1;
    let history = [json!({"role": "user", "content": "This is a connection test. Reply with the single word OK."})];
    let reply = client.send("You are being tested by balaur's setup.", &[tools::sh_definition()], &history, &mut |_| {})?;
    if reply.message.get("tool_calls").is_some() {
        return Ok("The model answered with a tool call.".into());
    }
    let text: String = reply.message["content"].as_str().unwrap_or("").trim().chars().take(200).collect();
    Ok(format!("The model said: {}", console::clean(text.lines().next().unwrap_or(""))))
}

/// What a failed test means, in plain words, with the server's own words after it.
fn explain(e: &Error, profile: &Profile) -> String {
    let url = &profile.base_url;
    let why = match e {
        Error::Unreachable(_) => format!(
            "balaur could not reach {url}. Check the address and the port, that the server is running, \
             and that this machine is online."
        ),
        Error::Silent(_) => "The server took the connection but answered nothing. It may still be loading the model: \
                             wait a minute and try again."
            .to_string(),
        Error::Status(401 | 403, _) => {
            "The server refused the request: the API key is missing, wrong, or not for this server.".to_string()
        }
        Error::Status(400 | 404 | 422, said) if said.to_lowercase().contains("model") => {
            let mut s = format!("The server does not accept the model name {:?}.", profile.model);
            let mut client = Client::new(profile.clone());
            client.attempts = 1;
            if let Some(ids) = client.models() {
                let shown: Vec<&str> = ids.iter().take(12).map(String::as_str).collect();
                s += &format!(" It lists: {}", shown.join(", "));
                if ids.len() > shown.len() {
                    s += &format!(", and {} more ({url}/models)", ids.len() - shown.len());
                }
                s += ".";
            }
            s
        }
        Error::Status(404, _) => format!(
            "There is nothing at {url}/chat/completions. The base URL is everything before \
             /chat/completions, and it usually ends in /v1."
        ),
        Error::Status(..) | Error::Broken(_) => "The test did not work.".to_string(),
    };
    let details: String = console::clean(&e.to_string()).chars().take(400).collect();
    format!("{why}\n(the details: {details})")
}

/// A provider name from the server's address: `192.168.1.20:9931` gives `192-168-1-20-9931`.
fn name_for(url: &str) -> String {
    let host = url.split("://").nth(1).unwrap_or(url).split('/').next().unwrap_or("");
    let name: String = host.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    if name.is_empty() { "server".into() } else { name }
}

/// Asks with the previous answer, or a hint, in brackets; Enter keeps the previous answer.
fn answer(ask: Ask, question: &str, previous: &str, hint: &str) -> Result<String, String> {
    let shown = if previous.is_empty() { hint } else { previous };
    let typed = ask(&format!("{question} [{shown}]: "), false).ok_or("setup stopped: no more input")?;
    Ok(if typed.is_empty() { previous.to_string() } else { typed })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_come_from_the_address() {
        assert_eq!(name_for("http://192.168.1.20:9931/v1"), "192-168-1-20-9931");
        assert_eq!(name_for("https://API.Example.org/v1"), "api-example-org");
        assert_eq!(name_for("http:///v1"), "server");
    }

    #[test]
    fn each_kind_of_failure_gets_its_own_explanation() {
        let p = provider::test_profile("t", "m");
        let said = |e: Error| explain(&e, &p);
        assert!(said(Error::Unreachable("could not reach x".into())).starts_with("balaur could not reach"));
        assert!(said(Error::Silent("nothing".into())).contains("still be loading"));
        assert!(said(Error::Status(401, "no".into())).contains("API key"));
        assert!(said(Error::Status(404, "404 page not found".into())).contains("nothing at"));
        // 127.0.0.1:9931 has no server in the tests, so no model list is added.
        assert!(said(Error::Status(404, "The model `m` does not exist".into())).contains("does not accept the model name"));
        assert!(said(Error::Status(500, "boom\u{1b}[2J".into())).ends_with("(the details: boom?[2J)"));
    }

    #[test]
    fn a_provider_is_saved_only_once_its_test_worked() {
        use crate::chat::fake::{answering, chunk, Answer};
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("balaur-setup-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let config = dir.to_str().unwrap();

        // The input ends at the first question: nothing is saved.
        assert!(run(config, &mut |_, _| None).is_err() && !dir.exists());

        // The server refuses the first test (no key) and takes the second.
        let (url, requests) = answering(vec![Answer(401, "", "no key".into()), Answer(200, "", chunk(json!({"content": "OK"}), "stop"))]);
        // Typed: the whole endpoint, no key, a model. After the refusal: Enter to try again,
        // Enter to keep the URL, a key, Enter to keep the model.
        let endpoint = format!("{url}/chat/completions/");
        let typed = [endpoint.as_str(), "", "m", "", "", "sk-test", ""];
        let (mut typed, mut asked) = (typed.into_iter(), Vec::new());
        let name = run(config, &mut |question, hidden| {
            // Nothing is on disk before a test has worked.
            assert!(!dir.join("providers").exists());
            asked.push((question.to_string(), hidden));
            typed.next().map(String::from)
        })
        .unwrap();
        assert_eq!(requests.join().unwrap().len(), 2);
        assert_eq!(asked.iter().filter(|(_, hidden)| *hidden).count(), 2, "only the key is typed unseen: {asked:?}");
        assert!(asked[4].0.contains(&format!("[{url}]")), "the answer before is offered again: {asked:?}");

        let saved = provider::profile(&name, config, &|_| None).unwrap();
        assert_eq!((saved.base_url, saved.model.as_str(), saved.key.as_deref()), (url, "m", Some("sk-test")));
        let mode = std::fs::metadata(dir.join("keys").join(&name)).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
