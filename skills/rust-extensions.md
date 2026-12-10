description: How to write an extension in Rust: a tool or hook as a small static binary you build, check, plug in, upgrade, roll back and remove. Load it with the `extensions` skill before writing one.

# Extensions written in Rust

An extension's `run` (a tool) and a hook's command are plain executables, so they can
be Rust programs. Nothing in balaur changes for that. This skill is the convention that
keeps such a program easy to plug in and easy to remove. Read the `extensions` skill
first: the contract (what arrives on stdin, what the exit code means) is the same.

Use Rust when the extension parses or builds structured data, must quote exactly, has
logic worth testing, or will grow. Stay with shell and `jq` for ten lines that call
other programs.

## Set up once

Cargo reads its settings from the folder it runs in and every folder above it. The
settings that make a static binary live in `~/balaur-os/.cargo/config.toml`, which a
crate under `~/.balaur` never sees. Give `~/.balaur` its own:

    mkdir -p ~/.balaur/.cargo ~/.balaur/extensions ~/.balaur/extensions.off
    cat > ~/.balaur/.cargo/config.toml <<EOF
    [build]
    target = "x86_64-alpine-linux-musl"
    target-dir = "$HOME/.cache/balaur/target"

    [target.x86_64-alpine-linux-musl]
    rustflags = ["-C", "target-feature=+crt-static"]
    EOF

- `+crt-static` links the C library into the binary: one file that depends on nothing
  installed, so a system upgrade can't break it.
- `target-dir` is one build folder shared by all your extensions, outside the folders
  balaur scans. The second extension reuses what the first compiled (measured on the
  development VM: 5.7 s for the first build with `serde_json`, 0.2 s for the next
  crate). It is a cache: deleting `~/.cache/balaur` loses nothing.
- Binaries land in `~/.cache/balaur/target/x86_64-alpine-linux-musl/release/<crate>`.

## One extension, one crate, one folder

    ~/.balaur/extensions.off/word_count/     while you build it
      tool.json       name, description, parameters (the `extensions` skill)
      README.md       What / Test / Needs / Remove
      Cargo.toml      Cargo.lock
      src/main.rs
      check           exits 0 when ./run (or the binary given as $1) answers correctly
      run             the binary, copied from the build folder
      run.prev        the binary before the last upgrade
      .gitignore      run, run.prev, run.next: binaries are built, not kept in git

Each extension is its own crate, not a member of a shared workspace: removing one is
then `rm -r` of one folder and nothing else has to be edited.

## The steps

Work in `~/.balaur/extensions.off/<name>/` (not scanned). `B` below stands for
`~/.cache/balaur/target/x86_64-alpine-linux-musl/release/<name>`.

| Step | Commands |
| --- | --- |
| Scaffold | `cargo new --bin --vcs none <name>`; add `serde_json = "1"` under `[dependencies]`; write `src/main.rs` from a template below, then `tool.json`, `README.md`, `check`, and `printf 'run\nrun.prev\nrun.next\n' > .gitignore` |
| Build | `cargo build --release --offline` |
| Test | `cargo test --offline`, then `cp B run.next && ./check ./run.next` |
| Install the binary | `mv run.next run` |
| Plug in | `mkdir -p ~/.balaur/extensions && mv ~/.balaur/extensions.off/<name> ~/.balaur/extensions/`, then commit in `~/.balaur` |
| Switch off | `mv` it back to `extensions.off/` |
| Upgrade | Switch off, edit, build, `cp B run.next`, `./check ./run.next`, `cp -p run run.prev`, `mv run.next run`, plug in, commit |
| Roll back | `mv run.prev run`; or `git revert` the source change and build again |
| Plug out | Do the README's "Remove" lines, `rm -r` the folder, commit |

`--offline` builds with the crates already on the machine (balaur's own build brought
`serde_json`). **A crate that is not there yet is a decision for the person**: building
it downloads it and runs its build scripts as your user, and the permission gate does
not ask about `cargo build`. Name the crate, say why you need it, and drop `--offline`
only after they agree. Prefer the standard library and `serde_json`.

## Template: a tool

`src/main.rs`. The input is one JSON object on stdin; the result goes to stdout; a
problem goes to stderr with a non-zero exit, worded so the model can fix its call.

```rust
use serde_json::Value;
use std::io::Read;

fn main() {
    if let Err(problem) = run() {
        eprintln!("{problem}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let mut text = String::new();
    std::io::stdin().read_to_string(&mut text).map_err(|e| format!("the input is not text: {e}"))?;
    let input: Value = serde_json::from_str(&text).map_err(|e| format!("the input is not JSON: {e}"))?;
    let path = input["path"].as_str().ok_or("give \"path\": the file to count")?;
    let body = std::fs::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"))?;
    println!("{} words", count(&body));
    Ok(())
}

/// The logic, apart from input and output, so that it can be tested.
fn count(text: &str) -> usize {
    text.split_whitespace().count()
}

#[cfg(test)]
mod tests {
    #[test]
    fn counts_words_not_spaces() {
        assert_eq!(super::count("  one two\nthree "), 3);
    }
}
```

Its `check`:

```sh
#!/bin/sh
# Exits 0 when the binary answers a sample call correctly. $1: the binary (default ./run).
cd "$(dirname "$0")"
printf 'one two three\n' > /tmp/word_count.check
[ "$(echo '{"path":"/tmp/word_count.check"}' | "${1:-./run}")" = "3 words" ]
```

## Template: a hook

The event is one JSON object on stdin. Print nothing for "no opinion", or one JSON
object; exit 2 with a reason on stderr to refuse.

```rust
use serde_json::{json, Value};
use std::io::Read;

fn main() {
    let mut text = String::new();
    // A hook that can't read its event has no opinion: exit 0, print nothing.
    if std::io::stdin().read_to_string(&mut text).is_err() {
        return;
    }
    let event: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    let command = event["tool_input"]["command"].as_str().unwrap_or("");
    if let Some(reason) = concern(command) {
        let answer = json!({"hookSpecificOutput": {"permissionDecision": "ask", "permissionDecisionReason": reason}});
        println!("{answer}");
    }
}

/// Why the person should see this command first, if they should.
fn concern(command: &str) -> Option<&'static str> {
    command.contains("git push").then_some("It publishes commits.")
}
```

Its `check` pipes one event that must be asked about and one that must not, and
compares both answers. Remember the rule from the `extensions` skill: no hook on every
command unless the person asked for one, and tell them `balaur --safe` when you plug a
hook in. A hook that is a binary fails in a new way: after a failed build the file is
simply missing, and a missing PreToolUse hook refuses every call. Building in
`extensions.off/` and running `check` before the `mv` is what prevents that.

## Three things that are not a tool

**A program that keeps running** (a daemon). A tool call can't start one: balaur stops
whatever a command leaves behind. Run it as an OpenRC user service instead: a script
in `~/.config/rc/init.d/` with `supervisor=supervise-daemon`, switched on and off with
`rc-update --user` and `rc-service --user`. It needs the `openrc-user` package and one
step as root so your services start at boot: ask the person, and try it on the
development VM first, since this has not been tried on Balaur OS yet. The tool that
talks to the daemon stays an ordinary `run`. Write the service under "Needs" and its
removal under "Remove". For a job that only has to outlive one command, `nohup` with a
log file is enough.

**A program for the person** (anything they run themselves on the terminal). Keep it in
the extension's folder as `bin/<name>` with a link in `~/.local/bin`, and write the link
under "Remove". balaur can't yet run a full-screen program for the person from inside a
conversation.

**A part of the system** (anything that runs as root or is installed outside your
home). That is not an extension. It goes through the change rules in
`~/balaur-os/PLAN.md` and the person's yes, and belongs in a package.
