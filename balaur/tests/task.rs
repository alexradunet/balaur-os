//! The program as a whole, run the way a sub-agent is: `balaur --session FILE --task TEXT`
//! against a model server that lives in this test. It covers what no unit test reaches: the
//! command line, the provider's files, the exit code and the answer file.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// A server that answers one request with a reply of `text`, ended the way `finish` says.
fn server(text: &str, finish: &str) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    let body = format!("data: {{\"choices\":[{{\"delta\":{{\"content\":\"{text}\"}},\"finish_reason\":\"{finish}\"}}]}}\n\n");
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut length = 0;
        loop {
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            if line.trim().is_empty() {
                break;
            }
            if let Some(n) = line.to_lowercase().strip_prefix("content-length:") {
                length = n.trim().parse().unwrap();
            }
        }
        reader.read_exact(&mut vec![0; length]).unwrap();
        write!(stream, "HTTP/1.1 200 OK\r\nconnection: close\r\ncontent-length: {}\r\n\r\n{body}", body.len()).unwrap();
    });
    url
}

/// A home folder for one test, with one provider at `url` and no extensions of its own.
fn home(test: &str, url: &str) -> PathBuf {
    let home = std::env::temp_dir().join(format!("balaur-task-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(home.join(".config/balaur/providers")).unwrap();
    std::fs::write(home.join(".config/balaur/providers/test.json"), format!(r#"{{"base_url":"{url}","model":"m"}}"#)).unwrap();
    home
}

fn balaur(home: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_balaur"))
        .args(args)
        .env("HOME", home)
        .env("BALAUR_HOME", home.join(".balaur"))
        .env("BALAUR_REPO", home.join("repo"))
        .env_remove("BALAUR_PROVIDER")
        .env_remove("BALAUR_MODEL")
        .env_remove("BALAUR_BASE_URL")
        .env_remove("TMUX_PANE")
        .current_dir(home)
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

fn mode(file: &Path) -> u32 {
    std::fs::metadata(file).unwrap().permissions().mode() & 0o777
}

#[test]
fn a_task_ends_with_its_answer_in_a_file_and_exit_0() {
    let home = home("done", &server("It is done.", "stop"));
    let log = home.join("sub1.jsonl");
    let out = balaur(&home, &["--session", log.to_str().unwrap(), "--task", "do it"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(String::from_utf8_lossy(&out.stdout).contains("It is done."));
    let answer = home.join("sub1.answer");
    assert_eq!(std::fs::read_to_string(&answer).unwrap(), "It is done.\n");
    assert_eq!((mode(&answer), mode(&log)), (0o600, 0o600), "the answer and the log are their owner's alone");
    assert!(!home.join(".balaur/session.jsonl").exists(), "the head's own session was not touched");
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn a_task_that_did_not_finish_is_an_error_and_leaves_no_answer() {
    let home = home("cut", &server("It is", "length"));
    let log = home.join("sub1.jsonl");
    let out = balaur(&home, &["--session", log.to_str().unwrap(), "--task", "do it"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("did not finish (length)"));
    assert!(!home.join("sub1.answer").exists());
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn an_argument_balaur_does_not_know_stops_it_before_anything_is_written() {
    let home = home("typo", "http://127.0.0.1:9/v1");
    let out = balaur(&home, &["--sesion", "sub1.jsonl", "--task", "do it"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("unknown argument --sesion"));
    assert!(!home.join(".balaur").exists() && !home.join("sub1.jsonl").exists());
    assert!(balaur(&home, &["--help"]).status.success());
    let _ = std::fs::remove_dir_all(&home);
}
