# AGENTS.md

Guidance for coding agents working in this repository.

## What this is

Balaur OS is a minimal operating system for a coding agent, headless or on a screen: Alpine Linux as shipped, plus what we write ourselves.

- **balaur** — the agent, a Rust program (`balaur/`). It talks to a model server, runs commands through one tool (`sh`), keeps its session log across restarts, and grows through extensions (`extensions/`) and skills (`skills/`). It is a line-based chat on the plain Linux console, or in a foot window under sway on a machine with a screen (the `gui` extension). Programs that keep running live in tmux sessions, which it drives through `sh`; we don't write our own terminal runtime.
- **The glue** — short POSIX shell: the installer (`install/install.sh`), the `balaur` command that builds the agent and keeps the previous build (`install/balaur`), `install/balaur-ship`, the shipped extensions, and `vm/vm.sh`.
- **screen** — our own bare-metal terminal. It is planned, postponed and not written; see ROADMAP.md.

A person installs Balaur OS to work with an agent and to learn how Linux works, with balaur explaining. So every choice should stay inspectable with stock tools.

Four files hold the design. Read the relevant one before proposing or changing anything:

- [PLAN.md](PLAN.md) — what is decided **and built**. The source of truth. It must stay under 30,000 characters, so that balaur can read it with one `sh` call.
- [ROADMAP.md](ROADMAP.md) — what is planned and not built, and what would start each part.
- [LEARN.md](LEARN.md) — the glossary, for a reader new to OS internals.
- [SOURCES.md](SOURCES.md) — where each claim comes from.

## Development environment (host side, not part of the OS)

- `vm/vm.sh` runs the development VM: Alpine under QEMU with UEFI. Its serial console is on the terminal that runs it. It also covers snapshots, screenshots (`shot`), `ssh`, raw `qmp`, and installs (`install` serves `install/install.sh`, the one-line installer for the VM and PCs). Run it with no arguments for usage. Disks and the ISO are git-ignored.
- `./check` runs every test of the repository and exits 0 only when all of them pass. Run it after any change, and add a test with every change of behaviour: this code is written by agents, and a test is what keeps the next agent from breaking it. `cargo` is not on the host, so there `./check` runs the shell checks and says that it skipped the Rust tests. Copy the tree into the VM and run all of it there:

      git ls-files -co --exclude-standard | tar cf - -T - | vm/vm.sh ssh 'cd ~/balaur-os && tar xf -'
      vm/vm.sh ssh 'cd ~/balaur-os && ./check'

  The copy adds and replaces files; a file deleted here is deleted there by hand. Each part also runs alone: `cargo test --locked` in `balaur/`, an extension's `check`, `install/check`. The tests of the core talk to a model server that lives in the tests (`chat::fake`), and the person's answers are a field of the agent (`Agent::ask`), so no test needs a model, a terminal or a key.
- `.github/workflows/check.yml` runs `./check` in Alpine on every pull request. It and the web page (`docs/index.html`, served by GitHub Pages from `/docs` on `main`) are the files here that name the repository's host, beside the README's links; the core and the extensions name none.
- The host side stays this small on purpose. This repository prepares Balaur OS, balaur included, as well as we can; after that, development happens inside the VM and balaur takes it over. Don't add host-side tooling (dashboards, editor or terminal-app integrations) beyond what running the VM needs.
- An agent drives the VM through the terminal that runs `vm/vm.sh run` (its serial console) and through `vm/vm.sh` for everything else.
- The development VM, and only it, has `/etc/doas.d/balaur-dev.conf`: `permit nopass balaur as root cmd balaur-ship`, added by the person. So an agent ships a change with `vm/vm.sh ssh 'doas -n balaur-ship'` and needs no password. Every other root step in the VM still asks the person, and the agent never types the person's password. The cost: the VM's own balaur can also ship a changed gate without the person. Never add this rule to an installed PC or to the installer.

## Rules that decide every choice

These come from PLAN.md. Apply them when suggesting libraries, packages or designs.

1. **Alpine as shipped.** Use Alpine's packages, kernel, initramfs, init scripts and defaults. Never rebuild or replace anything Alpine already packages. Our work starts above the login prompt.
2. **Pareto rule.** If something already in the image covers about 80% of a need, use it and stop. Add a bigger component only when a real need shows up in use, not in advance. A part that is planned but not built goes in ROADMAP.md with what would start it.
3. **Build what defines the OS, borrow the rest.** Programs we write are Rust. Glue is short POSIX shell (BusyBox ash must run it), and shell that guards something has a test. Fonts, keyboard layouts, Wi-Fi, DHCP and time sync are borrowed.
4. **Older, heavily tested wins ties.**
5. **Headless or desktop.** Everything works on a machine with no screen (SSH, the serial console, a server) and on one with a screen. The graphical session is one small compositor, sway, with balaur in a foot window (the `gui` extension); it starts only from the login on tty1 when a display device exists, falls back to the console when it fails, and never replaces a text way in. No desktop environment, and no web engine in the base: Firefox is installed when a login needs it, after the person's yes.
6. **Rust, as Alpine builds it.** Alpine's own rustc (target `x86_64-alpine-linux-musl`; no rustup), linked statically (`+crt-static`, in `.cargo/config.toml`; don't remove it), no `unsafe` code (`#![forbid(unsafe_code)]`), builds with `--locked`. C inside a dependency is accepted where no mature pure-Rust option exists (aws-lc-rs under rustls); the device carries `build-base`. Every crate added is code the device compiles: keep the list short.
7. **No D-Bus, no systemd, no udev** in the base unless a decision in PLAN.md changes that.
8. **Stay inside Alpine's boundaries.** A Balaur-specific system setting is a file named `balaur*` in a drop-in folder; don't edit a file a package owns.
9. **The core is fully agnostic, and every new feature of balaur is an extension, not core.** The core names and assumes no vendor or service: no model provider is built in or suggested anywhere, and neither is a git host or any other product. It is built only on open standards and on protocols many implementations share (HTTPS, JSON, JSON Schema, the Chat Completions shape, POSIX), and on libraries that are long-used and battle-tested. Whatever is tied to one service is always an extension, never core: a future GitHub extension, for example, lives in `extensions/` like any other, and the core gains no line for it.
10. **Choose what an AI can use and control.** For the core and for development, look for technologies an agent can drive by itself: every function reachable from a command line or a text protocol, state that can be read back as text, plain-text configuration, a non-interactive mode, exact exit codes, and good coverage in agents' training data. A tool that can only be clicked or watched is a tool the agent can't operate or extend. This is why terminals are tmux (every action is a command, the screen can be printed, a program's end can be waited for) and not a program we would have to read pixels from, and why the VM is driven through `vm/vm.sh` and a serial console.

The seven decision criteria (minimal, simple, capable, self-evolvable, agent-legible, headless or desktop, teaches) are defined in PLAN.md's first section.

## How balaur extends itself

balaur is meant to grow by its own hand, without changes to its core and without changes to anything Alpine ships. The core stays agnostic (rule 9): support for one provider, host or service, GitHub included, is an extension. When you add a capability, add it on one of these surfaces, and teach balaur to do the same in a skill:

| Surface | What it adds | Where it lives | Its skill |
| --- | --- | --- | --- |
| Extension | A tool, hooks, prompt text, a renderer that draws the chat | A folder in `~/.balaur/extensions/` (shipped ones: `extensions/` here) | `extensions`, `rust-extensions` |
| Skill | Instructions for a task | A markdown file in `~/.balaur/skills/` (shipped ones: `skills/` here) | `extensions` |
| tmux | Options, hooks, keys, logging for the terminals it works in | `tmux.conf` and `tmux.off.conf` inside an extension folder | `terminals`, `tmux-extensions` |
| The system | Packages, services, files in `/etc` | apk, OpenRC, etckeeper | `upgrades` |

Three things hold for every surface:

- **A folder is the plug.** Something is built and tried outside the scanned folder (`extensions.off/`), plugged in by moving it, and taken out by moving it back. Whatever it switched on has a written undo (`README.md` "Remove", `tmux.off.conf`).
- **Borrowed tools are extended from outside.** tmux, apk, OpenRC and the kernel console are used as shipped and driven through their own commands, configuration and hooks. Never patch or rebuild one.
- **A skill says only what was tried.** Each command in a skill was run on an installed Balaur OS, or is marked as not tried. When you add a surface or a mechanism, try it in the VM, write the skill, and record the trial in SOURCES.md.

## What the person's screen shows

balaur's chat runs on the Linux kernel console, over SSH in the person's own terminal, or, on a machine with a screen, in a foot window under sway (`extensions/gui`). Write balaur's output, prompts and skills for the console, which shows the least:

- The core prints the model's reply as raw text as it streams, and renders no Markdown (`show` in `agent.rs`). A renderer, an extension's executable `render`, draws replies, unasked tool calls and results in its place: it gets them as JSON lines and prints text with styles (`balaur/src/render.rs`). The shipped one is `look` (Markdown line by line; settings in `look.conf`). A change to how the chat looks is a change to `look` or a copy of it, not to the core. When balaur starts with a conversation, and after `/resume`, it shows the conversation again (`replay` in `agent.rs`): one run of the renderer for all of it, with what the person typed as a `user` event. A line typed at the prompt is never drawn again: the terminal has shown it. A line typed while balaur works is drawn again, as a `user` event, when it goes to the model after the tools (`steer_lines` in `agent.rs`): its echo was lost in the reply. One that starts with `/` or `$`, and the lines after it, wait for the prompt instead (`console.rs`), so that `/yolo off` stays a command.
- Tried in the VM with the kernel's own font (SOURCES.md): ASCII, Latin-1 accents, `â î`, box drawing, `•` and `→` show. `ă ș ț` and their capitals lose their marks; `▸ … — ✓ ✗` become `> . - v x`; emoji, CJK and `⚠` become `■`, one cell each. 16 colours, dim and bold work; 256 colours and truecolour are rounded to the 16. Use ASCII and common accented letters.
- `console::clean` prints control characters as `?`. Text from the model or a command can't move the cursor or change colours. The escape codes on the screen are balaur's own colours (dim, cyan, red) and what a renderer prints, of which `console::Styled` lets through styles and the 16 colours only: no renderer can move the cursor or redraw a line. The question balaur asks, the call it is about and balaur's notes never go to a renderer. Keep both rules when you change either file.
- The head balaur runs inside tmux, in the session `balaur` (`tmux -u`: without `-u`, tmux draws every non-ASCII character as `_`). It starts at boot (`install/balaur.start`, in `/etc/local.d`) and stays: the `head` extension makes Ctrl+D leave it running, Ctrl+B then Q quit it, and the person's leaving end yolo. The `hints` extension adds a second status row with the keys to know and a spinner while balaur works, shows the model and how full its context is at the right of the first row and lists the other tmux sessions (the agent's jobs, sub-agents) after them, one whose balaur asks the person something in red with a `?`, and binds Ctrl+B then B to come back to balaur. The `mail` extension counts the head's waiting mail at the left of the first row (`[balaur] mail 2`), and in a sub-agent's session says there who started it (`[sub1] of head`). Inside tmux, `─` showed as `-`.
- No images and no mouse in the chat. On a screen, the `gui` tool opens Firefox and other windows beside it (`extensions/gui/README.md`); the person types there, the agent never does. balaur draws no full-screen program in the chat: one the agent starts runs in its own tmux session, and the person switches to it (Ctrl+B then S). One the person starts with `$` (`$ vi notes`, or `$` alone for a shell) gets the chat's terminal until it ends; balaur then reads what it left on the screen back from tmux (`balaur/src/tmux.rs`).
- `balaur/src/system.md` tells the model the same in "The screen", and `extensions/look/prompt.md` tells it what `look` draws. Change them together.

## Editing the design files

- **Say only what is true today in PLAN.md.** A sentence about something unbuilt belongs in ROADMAP.md. The most damaging mistake this project has made was a plan that described guardrails the installed system did not have.
- The web page (`docs/index.html`) holds to the same rule: it says only what PLAN.md says is built, and its examples are marked as illustrations. When a choice it mentions changes, change the page too. `./check` keeps its install line equal to the README's.
- PLAN.md sections follow one shape: a **Decision** paragraph, then tables with a **Verdict** or **Status** column. ROADMAP.md keeps the same shape for planned parts. Terms are defined in LEARN.md, not inline.
- When a choice changes, update every place it appears: the section's Decision and table, *What the installer puts on the disk*, *The stack and the open decisions*, the skills and `balaur/src/system.md` if they mention it, and AGENTS.md. Contradictions between files are the most common mistake.
- Mark claims you have not checked against a source with *(unverified)*. Remove the marker only when you have a source, and add that source, with its URL and date, to SOURCES.md.
- Resolve an open decision by ticking it (`- [x]`) with a one-line outcome, or removing it once the decision text above reflects it.
- Write plainly: short sentences, no marketing language. LEARN.md is for a reader new to OS internals.
- Tables use GitHub-flavoured Markdown. Don't put `|` inside cells.
- `skills/extensions.md` is the extension contract as its author reads it; `balaur/src/ext.rs` and `balaur/src/render.rs` are the contract as it runs. Change them together.

## Safety rules for the system itself

What holds on an installed system, and what you must do because nothing enforces it:

- balaur runs as the normal user. A system change goes through `doas`, which asks for the person's password every time (the rule is `permit :wheel`, never with `persist` or `nopass`). Never add a doas rule without the person's yes. The one `nopass` rule is `/etc/doas.d/balaur-yolo.conf`, which only the person's `/yolo` adds and which exists only while yolo is on; never add it another way. The head balaur keeps running when the person leaves, so the `head` extension removes the rule then (`extensions/head/leave`), and the core stops running calls unasked once the rule is gone (`yolo_holds` in `agent.rs`). Keep both when you change either. (The development VM also has `balaur-dev.conf`, for `balaur-ship` only: see "Development environment".)
- Root has its own password, for the person's rescue login on the console. Never ask for it, never use `su`, and never write a design that needs it.
- `/etc` is a git repository kept by etckeeper. After changing a file there, commit it with a reason (`doas etckeeper commit "why"`). It holds `/etc/shadow`: never give it a remote, and never copy it.
- Ask the person, in words, before installing packages or crates, changing balaur's core, the kernel, firmware or boot loader, or deleting outside the home directory. The permission gate asks about the usual spellings of these, but it matches text and is not a boundary (`extensions/permission-gate/cases` lists the known gaps). Don't describe it as one, and don't lengthen its pattern list to chase a spelling.
- The shipped extensions are root's copy in `/usr/local/share/balaur`. A change to them reaches the device only through `doas balaur-ship`. A change to the repository itself leaves an installed system with plain git, as the `git` skill says, and the person chooses the way for each change: a pull request they open and merge by hand on the host's page, or a push straight to `main` (the gate asks them about that push once more). Ask which, in words, before sending a change, and never choose for them. A rule on the host, not the tool, decides whether `main` takes a push without a pull request.
- A new balaur binary never overwrites the running one: `balaur --rebuild` builds beside it, checks it starts, and keeps the previous build. Change one program per step.
- No kernel pin: an exact pin breaks a reinstall once mirrors drop that build. A kernel, firmware or boot loader upgrade is deliberate, needs a human yes and is tried in the VM first, with the Alpine USB stick as the rescue boot. Never touch the getties or the serial console. The login on tty1 and the serial console joins balaur (`/etc/profile.d/balaur.sh`), which `/etc/local.d/balaur.start` started at boot, and a bare `balaur` on any terminal joins the one head balaur in the tmux session `balaur` (`install/balaur`); On tty1 of a machine with a screen, the same login runs the `gui` extension's `session` first (sway) and runs balaur on the console when it fails; sway is never started by a service or a getty. tty2, SSH and root's logins stay plain shells, the way in when balaur cannot start: keep them that way.
- Secrets (Wi-Fi passwords, API keys) never go in a repository, and you never type, read or print one.

## Commits

- One logical change per commit.
- Subject: imperative, sentence case, no trailing period, under about 70 characters (e.g. "Run the RTX 5060 Ti on simpledrm instead of NVIDIA modules").
- Body: explain *why* the decision changed, not just what moved.
