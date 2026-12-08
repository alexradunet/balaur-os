//! The first-run setup. With no provider yet, balaur asks on the console for the three things
//! a model server needs: its URL, an API key (if it wants one) and the model. It sends a test
//! prompt and saves the provider only once the test works. When it doesn't, it says what is
//! wrong in plain words and asks again. No server or company is suggested.

use crate::chat::Client;
use crate::provider::{self, Profile};
use crate::tools;
use serde_json::json;
use std::io::{self, IsTerminal, Write};
use std::process::Command;

/// Asks, tests, saves. Returns the new provider's name.
pub fn run(config: &str) -> Result<String, String> {
    println!("balaur needs a model to talk to: a server that speaks OpenAI-style Chat Completions,");
    println!("hosted or your own (llama.cpp, Ollama, vLLM). Its documentation gives these three.\n");
    let (mut url, mut model, mut key) = (String::new(), String::new(), None::<String>);
    loop {
        url = answer("Base URL, everything before /chat/completions", &url, "for example http://192.168.1.20:9931/v1")?;
        // People often paste the whole endpoint; the base is what comes before it.
        url = url.trim_end_matches('/').trim_end_matches("/chat/completions").to_string();
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            println!("A URL starts with http:// or https://.\n");
            url.clear();
            continue;
        }
        let typed = ask_hidden(if key.is_some() {
            "API key, not shown (Enter keeps the one typed before, - for none): "
        } else {
            "API key, not shown (Enter if the server needs none): "
        })?;
        match typed.as_str() {
            "" => {}
            "-" => key = None,
            k => key = Some(k.to_string()),
        }
        model = answer("Model name", &model, "as the server spells it")?;
        if model.is_empty() {
            println!("The server needs a model name.\n");
            continue;
        }

        let name = name_for(&url);
        let mut profile = Profile::basic(&name, &url, &model, key.clone(), config);
        println!("\nSending a test prompt to {model} at {url} ...");
        let mut result = test(&profile);
        // A few servers reject the request for token counts; balaur can do without it.
        if result.as_ref().is_err_and(|e| e.contains("stream_options")) {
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
                if ask("Change the answers and try again? [Y/n]: ")?.to_lowercase().starts_with('n') {
                    return Err("no provider saved; balaur --setup tries again".into());
                }
                println!("Enter keeps an answer as it was.\n");
            }
        }
    }
}

/// One short request, shaped like every real one (balaur's tools included, since some servers
/// fail only when tools are sent), tried once so that a mistake shows at once.
fn test(profile: &Profile) -> Result<String, String> {
    let mut client = Client::new(profile.clone());
    client.attempts = 1;
    let history = [json!({"role": "user", "content": "This is a connection test. Reply with the single word OK."})];
    let reply = client.send("You are being tested by balaur's setup.", &[tools::sh_definition()], &history, &mut |_| {})?;
    if reply.message.get("tool_calls").is_some() {
        return Ok("The model answered with a tool call.".into());
    }
    let text: String = reply.message["content"].as_str().unwrap_or("").trim().chars().take(200).collect();
    Ok(format!("The model said: {}", text.lines().next().unwrap_or("")))
}

/// What a failed test means, in plain words, with the server's own words after it.
fn explain(e: &str, profile: &Profile) -> String {
    let url = &profile.base_url;
    let status = |code: &str| e.contains(&format!(" answered {code}"));
    let why = if e.starts_with("could not reach") {
        format!(
            "balaur could not reach {url}. Check the address and the port, that the server is running, \
             and that this machine is online."
        )
    } else if e.contains("sent nothing for") {
        "The server took the connection but answered nothing. It may still be loading the model: \
         wait a minute and try again."
            .to_string()
    } else if status("401") || status("403") {
        "The server refused the request: the API key is missing, wrong, or not for this server.".to_string()
    } else if (status("400") || status("404") || status("422")) && e.to_lowercase().contains("model") {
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
    } else if status("404") {
        format!(
            "There is nothing at {url}/chat/completions. The base URL is everything before \
             /chat/completions, and it usually ends in /v1."
        )
    } else {
        "The test did not work.".to_string()
    };
    let details: String = e.chars().take(400).collect();
    format!("{why}\n(the details: {details})")
}

/// A provider name from the server's address: `192.168.1.20:9931` gives `192-168-1-20-9931`.
fn name_for(url: &str) -> String {
    let host = url.split("://").nth(1).unwrap_or(url).split('/').next().unwrap_or("");
    let name: String = host.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    if name.is_empty() { "server".into() } else { name }
}

/// Asks with the previous answer, or a hint, in brackets; Enter keeps the previous answer.
fn answer(question: &str, previous: &str, hint: &str) -> Result<String, String> {
    let shown = if previous.is_empty() { hint } else { previous };
    let typed = ask(&format!("{question} [{shown}]: "))?;
    Ok(if typed.is_empty() { previous.to_string() } else { typed })
}

fn ask(prompt: &str) -> Result<String, String> {
    print!("{prompt}");
    let _ = io::stdout().flush();
    let mut line = String::new();
    if io::stdin().read_line(&mut line).map_err(|e| e.to_string())? == 0 {
        return Err("setup stopped: no more input".into());
    }
    Ok(line.trim().to_string())
}

/// `ask`, with the terminal's echo off while the answer is typed. The key goes from the
/// keyboard to its file and never into a conversation with the model.
fn ask_hidden(prompt: &str) -> Result<String, String> {
    let hidden = io::stdin().is_terminal() && Command::new("stty").arg("-echo").status().is_ok_and(|s| s.success());
    let answer = ask(prompt);
    if hidden {
        let _ = Command::new("stty").arg("echo").status();
        println!();
    }
    answer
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
}
