# Balaur OS — decisions in force

Dec 9, 2026 · @Alexandru-Cosmin Radu

This file holds what is decided **and built**. It is kept short enough to read in one go
(under 30,000 characters, the most one `sh` call returns). What is planned and not built
is in [ROADMAP.md](ROADMAP.md); the terms are explained in [LEARN.md](LEARN.md); where
each claim comes from is in [SOURCES.md](SOURCES.md).

**What exists today:** Alpine Linux 3.25 as shipped, installed by one script
(`install/install.sh`); **balaur**, the agent, a Rust program that talks to you as a
line-based chat on the plain Linux console, inside tmux, started at boot; ten shipped extensions (`permission-gate`,
`skills`, `read`, `write`, `edit`, `manuals`, `hints`, `look`, `head`, `mail`) and ten skills; one command, `./check`, that runs every test; compaction; sub-agents (a child balaur in tmux); a `balaur` command that builds the agent on the device and
keeps the previous build; tmux for programs that keep running; `/etc` under git
(etckeeper). **Not built:** `screen` (our own terminal). Balaur OS follows no proven
pattern: no other installable system whose only interface is an agent's terminal was
found, so treat every claim here as tried only as far as SOURCES.md says.

Items marked *(unverified)* come from background knowledge, not a checked source.

## Philosophy and decision criteria

Every option is judged against seven criteria. When two options tie, the older, heavily
tested one wins.

| Criterion | What it means here | Quick test |
| --- | --- | --- |
| Minimal | Fewest packages on disk and processes at runtime | Can you list every process after boot from memory? |
| Simple | One person can read it and reason about its failures | Can you explain how it breaks? |
| Capable | An agent can do real work in it: a shell, a compiler, a package manager, the network. A richer terminal (wide Unicode, mouse, images) is on the roadmap, not in v0 | Can balaur build and plug in a new tool for itself? |
| Self-evolvable | The agent can change the system on the device, and a change can be undone | Can a bad build be replaced by the one before it with one command? |
| Agent-legible | Common in agents' training data, well documented, and controllable by an agent: every function a command or a text protocol, every state readable as text | Will the agent write correct code against it on the first try, and can it drive it without a person's hands? |
| Terminal-only | No display server, compositor or web engine in the base | Does it run without Wayland, X11 or a browser? |
| Teaches | A person new to Linux can see how it works: stock tools with manual pages, plain-text configuration, nothing hidden behind our own layer | Can you find everything that differs from stock Alpine with `ls`, `cat` and `apk`? |

> **Base rule: Alpine as shipped.** We take Alpine's packages, kernel, initramfs, init scripts and defaults and build on top; we never rebuild or replace anything Alpine already packages. Our own work starts above the login prompt.

> **Pareto rule:** if something already in the image covers about 80% of a need, use it and stop. Add a bigger or newer component only when a real need appears in use, not in advance.

> **Build what defines the OS, borrow the rest.** The programs we write are Rust: balaur today. The glue around them (the installer, the `balaur` command, the shipped extensions, `vm/vm.sh`) is short POSIX shell, and shell that guards something has a test.

> **Stay inside Alpine's own boundaries.** Every Balaur-specific system setting is a file named `balaur*` in a drop-in folder (`/etc/profile.d`, `/etc/ssh/sshd_config.d`, `/etc/modprobe.d`); we don't edit files a package owns. What differs from stock Alpine is then `ls /etc/*/balaur*`, `apk audit`, `/etc/apk/world`, `rc-update show` and `/usr/local`.

## Architecture

balaur is one program on one terminal. It talks to the model, runs commands through one
tool, and keeps its conversation in a log that survives restarts.

### From power-on to agent

1. **Firmware (UEFI)** checks the hardware and finds the disk.
2. **Bootloader (GRUB)** loads the kernel.
3. **Kernel (`linux-lts`)** talks to the hardware; its console is what you see.
4. **initramfs (mkinitfs)** loads the drivers needed to reach the disk.
5. **init (BusyBox init, then OpenRC)** starts services in order.
6. **Device manager (mdev)** creates the files in `/dev` and loads drivers.
7. **Network**: the interface chosen at install gets an address by DHCP; BusyBox ntpd sets the clock.
8. **Login**: Alpine's getty asks for the user `balaur` and the password you chose.
9. **`balaur`**: there is one head balaur, in the tmux session `balaur`. `/etc/local.d/balaur.start` starts it at the end of the boot (OpenRC's `local` service), and a bare `balaur` typed on any terminal joins it or starts it (`tmux -u new-session -A -s balaur`; inside tmux, `switch-client`). On tty1 and the serial console, `/etc/profile.d/balaur.sh` runs `balaur` in place of the login shell: Ctrl+D leaves and logs out, and balaur keeps running; Ctrl+B then Q quits it. Sub-agents (`--session`), other arguments and calls without a terminal run a balaur of their own. Without tmux, balaur runs alone, and Ctrl+D quits it. The first time, it builds the agent (about a minute, offline: the installer fetched the crates) and asks for a model server. If the build fails, or the network is down, the head shows how to connect and asks what to do; ending would log tty1 out. tty2, SSH, tmux's other windows and root get a plain shell, where `balaur` joins the head.
10. **The agent** answers on that same console.

### What the installer puts on the disk

| Package | What it does | Needed because |
| --- | --- | --- |
| `alpine-base` (`linux-lts`, `musl`, `busybox`, `openrc`, `apk-tools`, `ifupdown-ng`, CA certificates) | Kernel, C library, shell and core commands, init, package manager, network config | Stock Alpine; nothing runs without it |
| `doas` | Runs one command as root after asking for your password | Every system change goes through it |
| `bash`, `git`, `jq` | The agent's shell; history of changes; JSON for shell extensions | The `sh` tool runs bash; extensions read their input with jq |
| `rust`, `cargo`, `build-base` | Compiler, build tool, C compiler | balaur builds itself on the device; its TLS crypto (aws-lc-rs) compiles C |
| `tmux` | Keeps terminals alive between commands; draws the status rows | balaur runs in it at login; the agent runs interactive and long-lived programs in it; you can attach and watch. The installer writes `~/.tmux.conf`, which loads each extension's `tmux.conf` |
| `etckeeper` | Keeps `/etc` in git, committing around every apk run | A change to the system's configuration can be seen and undone |
| `docs` (`mandoc`, `man-pages`, every package's `-doc`), `mandoc-apropos` | `man`, the manual pages (about 180 MB), and the index for `man -k` | The agent checks a flag before it uses it (the `manuals` extension); you read the same pages |
| `openssh` | Remote login | Only when the installer is given a key; passwords are off |

## Base system, init and device manager

**Decision:** Alpine Linux as shipped, with its own defaults: linux-lts, mkinitfs, GRUB on
UEFI, ext4, BusyBox init with OpenRC, mdev, ifupdown-ng, doas. Alpine is the only small
base that keeps a package manager on the device, which the agent needs to evolve the
system without a build host. These are still the defaults of Alpine 3.25's own installer.

| Option | For | Against | Verdict |
| --- | --- | --- | --- |
| Alpine Linux (musl, BusyBox, apk) | Tiny; apk on the device; Rust packaged; long-running | glibc-only binaries need workarounds | **Choose** |
| Void Linux | runit; a glibc variant | Less documentation agents know | Backup if glibc becomes necessary |
| Debian minbase | glibc, huge package set | systemd and a larger base | Fallback for hardware that needs glibc |
| BusyBox init + OpenRC | Alpine's default; `supervise-daemon` restarts a crashed service; OpenRC 0.64 also runs per-user services | Services are shell scripts | **Choose** |
| runit, s6, dinit | Good supervisors | Not Alpine's default | No: as shipped |
| mdev | Part of BusyBox, zero extra packages | No libudev | **Choose** |
| mdevd, eudev | More compatible | One more daemon | Only if a library demands them |

## balaur, the agent

**Decision:** balaur is a minimal coding agent in Rust. The design copies pi: a system
prompt under 1,000 tokens, a small fixed core, and every other feature added as an
extension the agent can write itself. The core is: a client for one wire protocol
(OpenAI-style Chat Completions, which most model servers share, hosted or self-hosted),
the agent loop, the append-only session log, one tool (`sh`), and the extension host.
No provider is built in or suggested: on the first run balaur asks for a server's URL,
API key and model, sends a test prompt, and saves them only once the test works.

| Part | What it does | How | Status |
| --- | --- | --- | --- |
| Model client | Talks to the model, streams replies | One protocol over HTTPS (ureq, rustls). Each reply goes back exactly as it came to the server that wrote it, and cut to the standard fields for any other, so `/model` can change the provider or the model in a conversation. 300 s of silence ends a request; 408, 409, 429 and 5xx are retried | Built |
| First-run setup | Asks URL, key and model; tests them | `balaur --setup`; explains a failure by its kind | Built |
| Agent loop | Model, tool calls, results, repeat | A few hundred lines | Built |
| `sh` tool | Runs one command | Its own bash process in its own process group; the terminal is lent to it while it runs, so doas can ask for the password and Ctrl+C stops the command, not balaur; a timeout kills the group; only the end of long output is kept | Built |
| `$` at the prompt | Runs a command the person types | `$ vi notes` gets the terminal itself, without hooks: output streams and a full-screen program works. `$` alone is the person's shell until they leave it. Ctrl+Z does not stop the command: balaur keeps no stopped jobs. Inside tmux, what the command left on the screen is read back from tmux (`capture-pane`) and goes to the model with the next message; outside tmux the model learns only how it ended. Each starts in the folder balaur was started in, like the model's commands: a `cd` ends with its command | Built |
| Extensions | Tools, hooks, prompt text and a renderer without recompiling | Folders, one process per call; rescanned before every request. Shipped ones in `/usr/local/share/balaur` (root's); yours in `~/.balaur/extensions` | Built |
| `read` tool | Prints a text file, or a range of its lines | A shipped extension in shell, jq and awk. One result holds at most 28,000 characters of whole lines and ends with the offset to go on from, because only the end of a long result is kept | Built |
| `write` tool | Writes a whole file, new or replaced | A shipped extension in shell and jq: the text lands exactly as given, and missing folders are made. The gate asks before a write to the core or a shipped extension | Built |
| `edit` tool | Changes one exact piece of a file's text | A shipped extension in shell and jq; it changes nothing unless the text is in the file once. The gate asks before an edit of the core or a shipped extension | Built |
| `manuals` | Read the manual before using a flag | A shipped extension with only `prompt.md`; it shows how to read `man` through `sh` (strip the overstrike with `sed`) and sends BusyBox commands to `--help` | Built |
| `hints` | The keys to know, what else runs, and whether balaur works or asks | A shipped extension: a second tmux status row with the keys, which changes after Ctrl+B, in scroll mode, in a window list and while balaur asks, and a spinner on it while balaur answers (hooks set tmux pane options). tmux's first row shows the model and how full its context is and the other sessions (jobs and sub-agents; red with `?` when one asks), and Ctrl+B then B comes back to balaur | Built |
| `head` | The head balaur stays when you leave | A shipped extension, in tmux. Ctrl+D detaches while balaur itself has the terminal; in a `$` shell or a running command it stays Ctrl+D. Ctrl+B then Q sends the real Ctrl+D, which quits. When the last terminal detaches, a hook removes the yolo rule | Built; the removal and the start at boot were tried with stand-ins only (SOURCES.md) |
| Skills | Task instructions | Markdown files loaded on demand | Built |
| Session log | History that survives restarts | Append-only JSONL, mode 600, one balaur at a time; a line cut by a crash is skipped. `/new` moves the log aside and starts an empty one; `/resume` lists those logs and goes back to one. A start and `/resume` show the conversation again | Built |
| Compaction | Keeps a long session inside the context window | `/compact`, or by itself before a message once a request used 80% of the profile's `context_window`. The model writes a summary (an empty or cut-off reply is not taken for one); a `{"compacted": ...}` line is appended, and only the summary and what follows are sent. The file keeps the whole history | Built |
| Console | The chat | Line input on the kernel console (inside tmux) or over SSH; text from the model and from commands is printed with control characters made harmless. The core renders no Markdown; a renderer does. A line typed while balaur works goes to the model after the tools running now; a `/` or `$` line, and the lines after it, wait for the prompt | Built |
| Renderer | An extension draws the chat | An extension's executable `render` gets each reply, each unasked tool call and each result as JSON lines (a conversation shown again in one run), and what it prints is shown with styles and the 16 colours let through and every other escape code made harmless, so it cannot move the cursor. The question, the call it is about and balaur's notes stay the core's. A renderer that fails is said once, the piece is drawn plainly, and the renderer is left out until its folder is plugged in again | Built |
| `look` | Markdown, colours and marks in the chat | The shipped renderer, in shell, jq and awk: headings, bold, code, lists and quotes are styled line by line; a table stays as typed. Settings in `look.conf`; a copy under another name in `~/.balaur/extensions` draws in its place | Built |
| Sending a change out | A change of the repository reaches its git host: a pull request the person opens, or a push straight to `main`, as they choose each time | The `git` skill, and plain git over ssh through `sh`: no tool of its own, no token, no provider. The branch is pushed and the person opens and merges the request by hand; or the commits go to `main`, never forced, and the gate asks about a push that names `main`. The skill also covers the ssh key and bringing `main` even afterwards | Built (a skill) |
| Terminals | Programs that keep running or need keystrokes | tmux sessions driven through `sh` (`new-session`, `send-keys`, `capture-pane`, `wait-for`); the person attaches to watch or to type a password. A skill; the core's only tmux code reads back what a `$` command printed (`tmux.rs`) | Built |
| Sub-agents | A task in a fresh context | `balaur --session FILE --task TEXT` in a tmux session the parent starts; the final reply is written beside the log (`sub1.answer`), a task that did not finish exits 1, and the parent waits on a tmux channel. The child's questions appear in its own pane, for the person (the `sub-agents` skill) | Built |
| `mail` | A parent steers a working sub-agent and hears from it | Shipped, in shell and jq. `tell` adds a line to the receiver's inbox, a file; hooks hand it over with the next tool result, the person's next message, or once as a turn ends. A parent gets a sub-agent's last reply when its turn ends. Nothing wakes a balaur at its prompt: tmux's first row counts the head's mail and names a child's parent | Built |

| Need | Choice | Why not the alternative |
| --- | --- | --- |
| HTTPS | ureq + rustls; crypto from aws-lc-rs (compiles C); trusted roots built in, not read from Alpine | reqwest needs an async runtime |
| JSON | serde_json | |
| Job control and signals | nix | std has no call to lend a terminal or block a signal |
| Concurrency | std threads | tokio is not needed for one conversation |
| Terminals | tmux, as shipped, extended through its own configuration and hooks | BusyBox has no multiplexer (only `openvt`, `nohup`, `setsid`). GNU screen can start a session, type into it and dump its screen to a file, but has no command to wait for a program or to read its exit status, pulls in PAM, and shares its name with our planned terminal |
| Keys and status on screen | tmux status rows (the `hints` extension), with balaur run inside tmux at login | Zellij (in Alpine) has a key bar but needs `--simplified-ui` on the console font and would be a second multiplexer; a full-screen TUI (ratatui) means rewriting the core and losing the terminal's scrollback; a line pinned by balaur itself is a core change (ROADMAP.md). The agent's jobs stay sessions of their own, listed in the row: as windows of the session `balaur` they would keep that session alive after balaur quits, so quitting would not log out and the next `balaur` would join a session with no balaur in it |
| Extensions | Child processes, JSON on stdin and stdout | Dynamic libraries can't load into a static binary; WebAssembly adds a runtime |

### What keeps it safe, and what does not

Read this as what holds today, not as intent.

- **One account is both you and the agent.** balaur runs as the user `balaur`. The doas rule is `permit :wheel`: any command as root, after your password, **every time** (no `persist`, so a password approves one command, not the next minutes). There is no preset password: the installer asks you for one.
- **Root is the rescue login.** The installer asks for a separate root password (or leaves root locked). It works on the console only, never over SSH; balaur does not know it and never asks for it. It is for the day the `balaur` account is broken.
- **What you approve is what runs.** Before the core asks "Run it?", it prints the whole call. A call that a hook rewrote is always shown and asked about. Keys typed before the question appeared don't answer it: they reach the model after the tools.
- **The core asks about any tool call that no hook allowed**, and a `PreToolUse` hook that crashes or times out refuses the call (it fails closed).
- **Yolo is the one exception, and only you switch it on.** Typed at balaur's prompt, `/yolo` adds `/etc/doas.d/balaur-yolo.conf` (`permit nopass balaur`) after your password, and commits it in `/etc`. Then no tool call is asked about, except one a hook rewrote, a hook's deny still holds, and root needs no password. `/yolo off`, quitting and leaving remove the file (leaving: the `head` extension), and balaur looks for the rule before it runs a call unasked; a balaur that starts while it exists only says so, since another balaur may be in yolo. The gate refuses any command of the agent's that names the rule, in yolo too, but it matches text. While the file exists, the agent is root and could keep it: the removal is balaur's habit, not a guarantee. The prompt reads `yolo ›` while it is on.
- **The permission gate only makes balaur quieter.** It allows everyday commands and asks about the usual spellings of root commands, installs, disk and boot changes, edits to balaur's core, and tools the agent wrote. It matches text, and `extensions/permission-gate/cases` lists 38 known ways past it. It catches a cooperative model's mistakes. It is not a boundary.
- **So "the agent asks before installing, changing its core or deleting outside your home" is an instruction to the model, backed by a text filter. It is not enforced.** What is enforced: root needs your password each time, and on an installed system the gate and the other shipped extensions belong to root, so the agent cannot rewrite them.
- **Not protected at all:** your home folder (the agent can read and delete it, keys included) and the network (it can send anything anywhere). The API key is kept out of logs, command lines and the environment of commands, and is safe from other users, but not secret from the agent.
- **Keys typed into a tmux session are not checked by anything**: the gate sees the `tmux` command, not what the keys do. The agent is told to ask first; a root command there still stops at the password, in the session's own terminal.
- **The way out of a broken extension:** `balaur --safe` starts without the extensions the agent wrote, once the head is stopped (`tmux kill-session -t balaur`).
- **`install/verify` checks these lines**, where a command can, on the installed system.
- Day-to-day growth happens in extensions and skills, not in balaur's Rust code.

## Networking and time

**Decision:** Alpine's defaults: ifupdown-ng with BusyBox udhcpc, BusyBox ntpd, the
mirror over https. `doas setup-interfaces -r` picks the interface and joins Wi-Fi; the
installer adds its `iw` and `wpa_supplicant` on a machine with Wi-Fi, and setup-disk the
firmware. A phone's USB tethering is a wired interface. `/etc/local.d/balaur-net.start` retries `ifup` when a Wi-Fi
interface appears late. Nothing listens unless the installer was given an SSH key (keys only).

| Option | For | Against | Verdict |
| --- | --- | --- | --- |
| ifupdown-ng + udhcpc | Already installed; one plain file (`/etc/network/interfaces`) | Static config | **Choose** |
| `setup-interfaces` + wpa_supplicant | Alpine's own; asks the network and password | By hand | **Choose** |
| NetworkManager, iwd, ConnMan | Automatic | D-Bus enters the base (iwd: *(unverified)*) | No |
| BusyBox ntpd | Already in the image | Basic | **Choose** |
| chrony | Accurate | One more daemon | Only if ntpd falls short |

## Self-evolution, updates and rollback

**Decision:** the agent changes the system in four places, each with its own way back.
There is no whole-system undo on real hardware: the Alpine USB stick and a reinstall
with the one-line installer are that undo, so the home folder is what to back up.

| What changes | How | The way back | Status |
| --- | --- | --- | --- |
| balaur itself | Source in `~/balaur-os`; `balaur --rebuild` builds with `--locked`, checks the new binary starts, then switches | The previous build is kept: `balaur --previous`; the source is in git | Built |
| Shipped extensions and skills | Root's copy in `/usr/local/share/balaur`; `doas balaur-ship` installs the repository's | `git revert`, then `doas balaur-ship` again | Built |
| The agent's own extensions | Folders in `~/.balaur/extensions`; built and checked in `extensions.off/` first | Move the folder out; `~/.balaur` is a git repository | Built (a convention, in the skills) |
| Alpine's packages | `/etc/apk/world` lists what was asked for; the `upgrades` skill stops for your yes on kernel, boot loader and core packages | apk keeps every downloaded file in `/var/cache/apk`, so the older package can be installed again | Built; no kernel pin (an exact pin breaks a reinstall when mirrors drop the build) |
| `/etc` | It is a git repository (etckeeper), readable by root only and with no remote. apk runs are committed automatically; after an edit, `doas etckeeper commit "why"` | `doas git -C /etc revert <commit>` changes the system itself, not a copy | Built |
| The whole machine | In the VM: a snapshot taken on the host (`vm/vm.sh snap`). On hardware: nothing | USB stick and reinstall | VM only |

**The installer** (`install/install.sh`): one line at the stock ISO's
prompt, `setup-alpine -f <URL>`, runs it. It calls Alpine's own setup-* tools in
setup-alpine's order, asks for the disk and a password, and erases the disk as its last
step. Running a script as an answer file relies on setup-alpine sourcing the file, which
its source does and its documentation does not promise. We don't build our own ISO.

### The change loop for balaur's own core

1. Ask the person: a change to the core needs their yes.
2. Commit the current state, edit, add a test for the change, then `./check` in `~/balaur-os`.
3. `balaur --rebuild`: the new binary is built beside the running one and replaces it only if it starts.
4. Restart balaur (Ctrl+B then Q, then `balaur`). If it misbehaves, `balaur --previous`, then `git revert`.

### The change loop for the repository itself

**Decision:** the person chooses, for each change, how it reaches `main`: a pull request
they open and merge on the host's page, or a push straight to `main`. balaur asks which, in
words, before it sends a change (the `git` skill), and the permission gate asks again about
a push that names `main`. Either way `main` is then fast-forwarded, and `doas balaur-ship`
installs extensions and skills. The installer clones this repository, so what is on `main`
is what every install gets. The question and the gate are not a
boundary: both go by words. What holds is a rule on the host, which is the person's to set.
On GitHub, where this repository is, a ruleset requires a pull request for `main`
(SOURCES.md), so a direct push is refused there today. `.github/workflows/check.yml` runs
`./check` in Alpine on every pull request (SOURCES.md); made a required check of that
ruleset, it keeps a change that fails a test out of `main`.

### The checks

**Decision:** one command, `./check` at the root of the repository, runs every test and
exits 0 only when all pass; a part that cannot run where it is called is said and skipped.
A change of behaviour comes with its test.

| Check | What it covers | Status |
| --- | --- | --- |
| `cargo test --locked` | The core, against a model server that lives in the tests: the agent loop, every hook event, the person's yes and no, retries, the session log; and the whole program run as a sub-agent | Built |
| `extensions/*/check` | Each shipped extension that holds a program; the gate's table of 119 commands | Built |
| `install/check` | The `balaur` command (a new build beside the old, the way back, the head's questions when it fails), `balaur-ship` and the start at boot, without root | Built |
| `install/verify` | An installed system against "What keeps it safe" above | Built; the part only root can read was tried on stand-in files |
| The installer | A whole install, by hand, in the VM | Not automated: it asks for passwords |

### Guardrails

- A change to balaur's core, a new package, a new crate, and a kernel, firmware or boot loader upgrade each need a human yes.
- Change one thing per step, and never balaur together with another program it depends on.
- The getties are as Alpine ships them and are never touched. tty2 gives the user `balaur` a plain shell, and root gets a plain shell on every console: the ways in when balaur cannot start.
- Secrets (passwords, API keys) live outside every repository.

## Language

**Decision:** Rust for the programs we write, built with the rustc Alpine ships (1.100 in
3.25; target `x86_64-alpine-linux-musl`; no rustup) and linked statically (`+crt-static`
in `.cargo/config.toml`), so a binary depends on the kernel alone and survives an `apk
upgrade`. Alpine's rustc links dynamically by default, so the flag is required. "Rust"
does not mean "cargo alone": aws-lc-rs, under rustls, is C, so the device carries a C
compiler. The crate forbids `unsafe` code, declares the oldest Rust it needs, and has
three direct dependencies.

| Option | For | Against | Verdict |
| --- | --- | --- | --- |
| Rust | One toolchain; static musl builds with one flag; memory safety in a program an agent edits | Slow builds on small machines | **Choose** |
| Go | Quick to write; static binaries | A second toolchain on the device | Viable for a helper, not chosen |
| C | Every reference program is C | Memory bugs in code an agent rewrites | No |

## The stack and the open decisions

| Layer | Choice | Status | Fallback |
| --- | --- | --- | --- |
| Base | Alpine Linux 3.25 | Built | Debian minbase |
| Install | Stock ISO + `install/install.sh` | Built | A tiny-cloud seed running the same script |
| Init, devices | BusyBox init + OpenRC; mdev | Built (stock) | runit; mdevd |
| Agent | balaur | Built | |
| Display and keyboard | The kernel console; Alpine's `setup-keymap` | Built (stock) | `screen`, see ROADMAP.md |
| Terminals | tmux | Built (stock, with a skill) | |
| Network, time | ifupdown-ng + udhcpc; `setup-interfaces` for Wi-Fi; BusyBox ntpd | Built (stock) | |
| Rollback | Previous build, package cache, git (source, `~/.balaur`, `/etc`), VM snapshots | Built | See the table above |
| Model providers | Any server speaking Chat Completions; none suggested | Built | A translating proxy for one that doesn't |

### Open decisions

- [ ] **A sandbox for commands.** `bubblewrap` is in Alpine main and needs no root *(unverified on 3.25)*. Wrapping each `sh` call would protect the home folder and the network from a mistaken command. Build it when a real task shows the need.
- [ ] **Private certificates.** balaur trusts only public certificate authorities, so a home server with its own certificate is reachable over `http://` only.
- [ ] **The first release tag.** The installer clones the main branch (`BALAUR_REF` picks another). Tag `v0.1.0`, and point the README and the installer at it, after an install on a real machine and a session with a real model server.
- [ ] **A firewall.** Worth its package the day a second service listens.
- [x] **balaur as a part of the system** (Dec 11, 2026): a head that starts at boot and stays. What was left out is in ROADMAP.md.
- [x] **One account**, for now: you and the agent are the same user, and root takes your password each time. A second user for the agent's commands would put a real boundary around your home, but a short doas list is hardly possible (even "may run apk" equals root). The sandbox above is the cheaper next step.
- [x] **Licence:** MIT.
