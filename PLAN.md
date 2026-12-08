# Balaur OS — technology decisions

Dec 7, 2026 · @Alexandru-Cosmin Radu

**Recommended v0:** Alpine Linux (musl, OpenRC, mdev) running two Rust programs we write ourselves, **balaur** (the agent, which also owns the terminals) and **screen** (bare-metal terminal), built on mature libraries for everything that is a solved problem: evdev with xkbcommon for keyboards, alacritty_terminal for terminal emulation, drm-rs for display, wpa_supplicant and udhcpc for networking. Self-evolution runs through a git-tracked system, on-device builds and A/B binaries.

Items marked *(unverified)* come from background knowledge, not a source checked for this doc.

## Contents

- [Philosophy and decision criteria](#philosophy-and-decision-criteria)
- [Architecture](#architecture)
- [Base system, init and device manager](#base-system-init-and-device-manager)
- [balaur, the agent](#balaur-the-agent)
- [Terminal emulation core](#terminal-emulation-core)
- [screen: display and input](#screen-display-and-input)
- [screen: text, rendering and images](#screen-text-rendering-and-images)
- [Networking and time](#networking-and-time)
- [Self-evolution, updates and rollback](#self-evolution-updates-and-rollback)
- [Language and agent runtimes](#language-and-agent-runtimes)
- [Recommended stack v0 and open decisions](#recommended-stack-v0-and-open-decisions)
- [Adversarial review, Dec 7, 2026](#adversarial-review-dec-7-2026)
- [Sources](#sources)

## Philosophy and decision criteria

Every option below is judged against six criteria. When two options tie, the older, heavily tested library wins; custom code is reserved for the two programs that define the OS.

| Criterion | What it means here | Quick test |
| --- | --- | --- |
| Minimal | Fewest packages on disk and processes at runtime | Can you list every process after boot from memory? |
| Simple | One person can read it and reason about its failures | Can you explain how it breaks? |
| Capable | A full terminal: Unicode, true colour, mouse, kitty graphics, networking | Does a modern agent TUI render correctly? |
| Self-evolvable | An agent can change it on the device and roll back | Can it be rebuilt and swapped without losing sessions? |
| Agent-legible | Common in agents' training data, well documented | Will the agent write correct code against it on the first try? |
| Terminal-only | No display server, compositor or web engine in the base | Does it run without Wayland, X11 or a browser? |

> **Rule of thumb:** build what defines the OS (balaur, screen); borrow what is solved and boring (fonts, keyboard layouts, Wi-Fi, DHCP, time sync).

> **Base rule: Alpine as shipped.** We take Alpine's packages, kernel, initramfs, init scripts and defaults and build on top; we never rebuild or replace anything Alpine already packages. Our own work starts above the login prompt.

> **Pareto rule:** if something already in the image covers about 80% of a need, use it and stop. Add a bigger or newer component only when a real need appears in use, not in advance. Fewer parts means less for the agent and the core to juggle, and a smaller system the agent can fully understand.

## Architecture

balaur is the agent: it talks to the model, works through terminals it owns, and keeps both its conversation and those terminals alive across restarts. screen is only its window, so the agent can rebuild the UI freely.

### From power-on to agent: what the minimal OS needs

A working agent OS needs ten things to happen in order; everything else is optional. Each step names the piece that does it, so you can see why every package in the image exists.

1. **Firmware (UEFI)** — built into the motherboard. It checks the hardware, finds a bootable disk and sets up a basic framebuffer so something can appear on screen.
2. **Bootloader** — loads the kernel file into memory and starts it. Optional: UEFI can start a Linux kernel directly (the "EFI stub").
3. **Kernel** — the one program that talks to hardware. Drivers live inside it or are loaded later as modules.
4. **initramfs** — a tiny temporary filesystem in RAM that the kernel runs first. It loads the drivers needed to reach the real disk, then hands over to it.
5. **init (PID 1)** — the first real process, parent of all others; it must never exit. BusyBox init hands work to OpenRC, which starts services in order.
6. **Device manager (mdev)** — reacts to the kernel announcing hardware: creates files in `/dev`, loads driver modules and firmware.
7. **Network** — interfaces come up, Wi-Fi authenticates, DHCP gets an address, BusyBox ntpd sets the clock.
8. **balaur** — starts as your normal user, restores its session log and keeps terminals alive.
9. **screen** — takes over the display and keyboard and connects to balaur.
10. **Agent** — is balaur itself. You talk to it on screen (or on the plain console in v0), and it opens terminals as it works.

### The smallest package set

Package names are Alpine's, approximately; check with `apk search` before relying on them. openssh and tmux are left out on purpose: both are open decisions.

| Package | What it does | Needed because |
| --- | --- | --- |
| `linux-lts` + firmware for your hardware | Kernel, driver modules, device firmware | Nothing runs without it |
| `musl` | The C library every program uses to talk to the kernel | Almost every binary links it |
| `busybox` | Shell, core commands, init, mdev, udhcpc in one binary | The whole basic userspace |
| `alpine-baselayout` | Standard directories and files (`/etc`, `/home`, `/etc/passwd`) | Programs expect them |
| `openrc` | Starts and supervises services in order | Boot ordering and restarts |
| `apk-tools` | Package manager | The agent installs software with it |
| `ifupdown-ng`, `wpa_supplicant`, `wireless-regdb` | Network configuration and Wi-Fi | The agent needs the internet |
| `ca-certificates` | Trusted HTTPS roots (the clock comes from BusyBox ntpd) | HTTPS fails without both |
| `bash`, `git` | Shell for the agent; history of every change | Claude Code needs bash; rollback needs git |
| `jq` | Reads and writes JSON from shell scripts | balaur's extensions are small shell scripts that read their input as JSON |
| `doas` | Runs a command as root under a rule list | balaur's system changes go through it |
| `xkeyboard-config` (with `libxkbcommon`) | Keyboard layouts | screen's keyboard, Romanian layout included |
| Fonts (names to check) | One monospace, one symbols and one monochrome emoji font | screen draws text with them |
| `rust`, `cargo`, `build-base` | Compiler, build tool, and a C compiler with musl headers | Self-evolution rebuilds balaur and screen on the device; ring (the TLS crypto under rustls) and xkbcommon need a C toolchain to build; screen's static build also needs `libxkbcommon-static` |
| balaur, screen, the agent | Our two programs; balaur is the agent | The point of the OS |

## Base system, init and device manager

**Decision:** Alpine Linux as shipped, with its own defaults (linux-lts kernel, mkinitfs, BusyBox init + OpenRC, mdev, ifupdown-ng). Alpine is the only small base that keeps a package manager on the device, which the agent needs to evolve the system without a build host. We build on top of it, not underneath it.

**Learn: distributions, libc, init and devices**

- **Kernel vs distribution** — "Linux" is only the kernel. A distribution adds the userspace programs, a package manager and default settings around it.
- **Userspace** — everything that runs outside the kernel: the shell, tools, daemons, your apps.
- **libc (glibc vs musl)** — the C library almost every program calls to open files, allocate memory or use the network. glibc is the large standard one (Debian, Ubuntu); musl is small and simple (Alpine). A program built against one usually won't run on the other.
- **Static vs dynamic linking** — a static binary carries its libraries inside it and runs almost anywhere; a dynamic one loads them from the system at start.
- **BusyBox** — one small binary that acts as hundreds of Unix commands: sh, ls, mount, init, mdev, udhcpc and more.
- **Package manager** — installs and removes software and its dependencies. On Alpine, `/etc/apk/world` lists only what you asked for, so it doubles as the system's shopping list.
- **init / PID 1** — the first process the kernel starts. Every other process descends from it; if it dies, the kernel panics.
- **Daemon and supervisor** — a daemon is a background program with no terminal. A supervisor watches daemons and restarts them when they crash.
- **Device manager** — when hardware appears, the kernel sends an event (a "uevent"). The device manager reacts: creates the file in `/dev`, sets permissions, loads the driver and its firmware.
- **`/dev`, `/sys`, `/proc`** — virtual filesystems: devices as files, hardware details, and running processes, all readable with ordinary file tools.

### Base distribution

| Option | Maturity | For our philosophy | Against | Verdict |
| --- | --- | --- | --- | --- |
| Alpine Linux (musl, BusyBox, apk) | Long-running; widely used as a container base | Tiny; apk on the device; Rust/cargo packaged; diskless RAM mode | glibc-only binaries need workarounds; no NVIDIA driver packaged for Blackwell (the RTX 5060 Ti runs on simpledrm, see [Hardware extras](#hardware-extras-in-the-image)) | **Choose for v0** |
| Buildroot | Industrial; Home Assistant OS is built on it | Smallest, reproducible single image, total control | No package manager on device: every agent change means a full rebuild on a host | No: we build on Alpine as shipped |
| Void Linux (musl or glibc, runit) | Mature, smaller community | runit supervision; glibc variant if needed | Less documentation agents know well | Backup if glibc becomes necessary |
| Debian minbase (mmdebstrap) | Very mature | glibc, huge package set, best agent familiarity | systemd and a larger base | Fallback for hardware that needs glibc or NVIDIA |
| NixOS | Mature | Atomic generations give the best rollback; declarative config the agent can edit | Large, opaque closure; the opposite of minimal | Alternative if rollback outranks minimalism |

### Init and supervision

| Option | Maturity | For | Against | Verdict |
| --- | --- | --- | --- | --- |
| BusyBox init + OpenRC | Alpine's default | Dependency ordering; supervise-daemon restarts crashed services *(unverified detail)*; nothing to add | Services are shell scripts | **Choose for v0** |
| BusyBox init alone (inittab respawn) | Decades old | Almost no code; one respawn line per service | No ordering or dependencies | Fine for the first QEMU experiments |
| runit | Mature (Void's init) | Tiny supervisor; a service is one run script | No dependency ordering | Good alternative |
| s6 / s6-rc | Mature, rigorous | Best supervision and readiness signalling | Steep learning curve; less familiar to agents | Overkill for v0 |
| dinit | Newer (Chimera's init) | Dependencies and supervision in one readable config | Smaller user base | Watch |
| systemd | Dominant | Does everything; agents know it best | Opposite of minimal | No |

### Device manager

Alpine supports three device managers and picks between them with `setup-devd` (Alpine wiki).

| Option | For | Against | Verdict |
| --- | --- | --- | --- |
| mdev (part of BusyBox, Alpine default) | Zero extra packages | Provides no libudev, so libinput hotplug won't work | **v0**, paired with raw evdev input |
| mdevd | mdev-compatible, standalone, more efficient; rebroadcasts events for libudev-zero | One more daemon | Switch to it if we adopt libinput |
| eudev | Full libudev, best compatibility | Largest and most complex | Only if a library demands real udev |

## balaur, the agent

**Decision:** balaur is a minimal coding agent written in Rust that is also the terminal runtime. You talk to balaur; it works through terminals it owns, and you can watch or take over any of them. The design copies pi: a system prompt under 1,000 tokens, and every feature beyond a small core added as an extension the agent can write itself. The core is fixed: a client for one wire protocol, OpenAI-style Chat Completions, which most model servers share, hosted or self-hosted; the agent loop, the append-only session log, one tool (`sh`), and the extension host. `sh` runs each command as its own subprocess, as mini-swe-agent and DeepSeek's harness do. It is our own tool rather than any provider's built-in shell tool, so balaur isn't tied to one provider. No provider is built into the protocol either: each is a small file, so balaur works the same against a hosted service or a model on the next machine. On the first run balaur asks for a server's URL, API key and model, sends a test prompt, and writes that file only once the test works; when it fails, it says why in plain words. An extension is a folder with any of a tool (`tool.json` plus an executable `run`), hooks (`hooks.json`, in the contract Claude Code and Codex share) and prompt text (`prompt.md`); skills are markdown files. read, write and edit tools come when transcripts show `sh`-based file edits failing; the `term.*` tools and sub-agents come when a task needs them. Terminal handling keeps herdr-core's proven split, where separate holder processes own each PTY.

**Learn: agents, tools and terminals**

- **Harness** — the program around the model: the loop, the tools, the session, the interface. pi, Claude Code and balaur are all harnesses.
- **Agent loop** — send the conversation and the list of tools to the model; it answers with text or tool calls; the harness runs the tools, adds the results and asks again, until the model answers without calling a tool.
- **Tool call** — a structured request the model emits (a tool name plus JSON arguments), which the harness executes on its behalf.
- **System prompt** — the standing instructions sent with every request. Short prompts leave more room for the actual work.
- **Context window and compaction** — the model can read only so many tokens at once. Compaction replaces older turns with a summary so long tasks can continue.
- **Streaming (SSE)** — the model's reply arrives piece by piece over one HTTP response, so you see it as it's written.
- **Extension** — a capability added without touching the core. In balaur, a folder holding a tool (an executable plus a JSON description of its inputs), hooks, or prompt text.
- **Hook** — a program the harness runs at a fixed moment (before a tool call, after it, when a prompt arrives, when the model stops). It reads the event as JSON and can allow, deny or change what happens next. Exit code 2 means "block".
- **Fail closed** — when a safety check breaks, the safe outcome wins: a permission hook that crashes blocks the call instead of letting it through.
- **Wire protocol** — the format of requests and replies on the network. balaur speaks one: OpenAI-style Chat Completions, which self-hosted servers (llama.cpp, vLLM, Ollama) and many hosted services speak. A server that speaks another can sit behind a translating proxy such as LiteLLM.
- **Provider** — where a model comes from: a hosted service, or a server you run yourself. In balaur a provider is only a JSON file (base URL, model, where the key lives), written by the first-run setup or by hand; none is built in, so adding one never means code.
- **Prompt cache** — a server can skip re-reading the start of a request it has already seen. balaur keeps the system prompt and tool list identical between requests until an extension changes, so the cache keeps working.
- **Reasoning** — text some models write before they answer ("thinking"). Each server streams it in its own field, and several want it sent back with the reply so the model can carry on a tool loop.
- **Prefill** — the model reading the whole prompt before it writes the first word. On a CPU it can take minutes for a long conversation, which is why balaur waits through long silences and why the prompt cache matters.
- **Skill** — a markdown file of instructions the agent loads when a task calls for it.
- **Sub-agent** — another agent the main one delegates to. Here, usually another balaur process with its own task and a fresh context; Claude Code or Codex only if balaur has installed them.
- **PTY and holder** — a PTY is the kernel's fake terminal a program runs in; a holder is a tiny process that keeps it open, so terminals survive a balaur restart.
- **Subprocess vs PTY** — a subprocess runs one command and ends, so its output and exit code are exact. A PTY keeps an interactive program running (a shell, an editor, another agent); knowing when a command inside it has finished takes guesswork, which is why balaur's bash tool uses subprocesses and keeps PTYs for the `term.*` tools.
- **OSC 7501** — an escape sequence agents print to report idle, working or blocked; balaur reads it from sub-agents.

### Parts of balaur

| Part | What it does | Minimal choice |
| --- | --- | --- |
| Model client | Talks to the LLM and streams replies | One protocol, OpenAI-style Chat Completions, streamed over raw HTTP (ureq). No provider is built into the protocol: each is `~/.config/balaur/providers/<name>.json`, written by the first-run setup (URL, key and model, checked with a test prompt) or by hand (base URL, model, optional `extra` request fields), with its key in `~/.config/balaur/keys/<name>` (mode 600) or none for a server on your own network. Each reply goes back exactly as it came, fields balaur doesn't know included, to the provider and model that wrote it, and cut down to the standard fields for any other: servers attach reasoning and signatures they need back (DeepSeek rejects a tool loop without its `reasoning_content`), and strict servers reject fields other servers invented. A request ends after 300 s of silence (`idle_timeout`); 408, 409, 429 and 5xx are retried, waiting what `retry-after` asks for up to two minutes |
| Agent loop | Model → tool calls → results → repeat | A few hundred lines; pi-style short system prompt |
| Core tools | `sh` only; read, write, edit added as extensions when they prove their worth | `sh` runs each command as its own bash subprocess in its own process group: exact exit codes and end of output, no pagers or hangs to detect; a timeout kills the whole group. Commands using doas get the terminal, so the person's password is the approval. read/write/edit are a reliability choice (exact edits, no shell quoting), not a necessity |
| Terminal tools (after v0) | `term.open`, `term.send`, `term.read`, `term.close` | Drive interactive programs in PTYs, including sub-agents |
| Sub-agents | Delegate a subtask with a fresh context | Another balaur process (same binary, own session log) in a terminal the parent owns; the parent watches it and reads its result |
| Extensions | New tools, hooks and prompt text without recompiling | Folders in `~/balaur-os/extensions` (shipped) and `~/.balaur/extensions` (written later; can't take a shipped name). A tool runs as one process per call: input JSON on stdin, result on stdout. Hooks run as one process per event. Rescanned before every request, and the system prompt and tool list are rebuilt from them, so a new extension is live on the next request; while nothing changes they stay byte for byte the same |
| Skills | Task-specific instructions | Markdown files loaded on demand |
| Session log | History that survives restarts | Append-only JSONL, one Chat Completions message per line, exactly as sent to the model that wrote it; a line before each reply names its provider and model. Each tool result is written as soon as it exists; a tool call left open by a crash is answered as interrupted on resume. Compaction when context fills: not built yet |
| PTY holders | Keep terminals alive | Separate processes, unchanged from the earlier design |
| Client API | Lets screen (or SSH) show the chat and terminals | JSON lines over a unix socket, with a framed mode for raw terminal bytes. It opens with a hello carrying a protocol version, and balaur also accepts the previous version, so balaur and screen can change in separate steps. On every (re)connect balaur sends each terminal's current screen, since a restarted screen starts empty |

### Build or reuse

| Option | For | Against | Verdict |
| --- | --- | --- | --- |
| Build balaur (Rust, pi-style) | Exactly our design; small; the agent can grow it | We write the loop, tools and the model client | **Choose** |
| pi itself | Proven minimal design; the agent can write an extension and reload it | TypeScript on Node or Bun; adds a JavaScript runtime to the base | Reference design |
| dirge | Rust, inspired by pi; about 8 MB RAM idle, 36 MB binary | Has grown MCP, LSP, tree-sitter and plugins; default build needs a C toolchain | Read for ideas |
| Claude Code or Codex as the main agent | Most capable today | Large; not ours to evolve | Optional sub-agents: balaur proposes them when a task fits and installs only with your yes |
| herdr-core | Proven terminal runtime | Not an agent | Reference for PTYs and protocol |
| tmux | Battle-tested sessions | Not an agent | Emergency fallback |

### Libraries inside balaur

| Need | Lean choice | Heavily tested alternative |
| --- | --- | --- |
| HTTPS | ureq + rustls (crypto from ring, which compiles C and assembly) | reqwest on tokio |
| Streaming replies | Parse SSE lines by hand | eventsource-stream |
| JSON | serde_json | — |
| PTYs | rustix only | portable-pty |
| Concurrency | std threads | tokio |
| Terminal state | alacritty_terminal | — |
| Session storage | JSONL files | SQLite via rusqlite |
| Console chat (v0) | Plain line reading from stdin; the kernel console already gives backspace and Ctrl+U | rustyline, if history or completion become a need |
| Extensions | Child processes, JSON over stdin/stdout | WASM via wasmtime, later |

### Rules that keep it safe

- balaur runs as your user; system changes go through `doas` with a narrow rule list.
- It asks you before installing any package or program, changing its own core, changing screen while screen runs as root, the kernel or firmware, or deleting outside your home.
- Day-to-day growth happens in extensions and skills, not in balaur's Rust code.
- The core asks you before any tool call that no hook allowed, and a `PreToolUse` hook that crashes or times out blocks the call. The policy itself is an extension, `permission-gate`: it allows ordinary commands and asks before installs, root commands, disk, kernel and power changes, edits to balaur's core or a shipped extension, deletes outside your home, and tools from extensions balaur wrote itself. Its patterns catch mistakes, not an adversary; doas and your password stay the real boundary.
- The session log is append-only, so a crash or restart resumes mid-task.
- v0 needs no screen: balaur's chat runs as a line-based prompt on the plain Linux console.
- The installer leaves `/etc/balaur/default-password` while the preset password is in use. On its first start balaur checks for it and asks the person to change the password; BusyBox has no `chage` to force that at login.
- Sub-agents are balaur processes by default. balaur may propose Claude Code or Codex when a task fits, and installs them only after you agree; Claude Code installs from Anthropic's signed apk repository (`apk add claude-code`), so it shows up in the git-tracked package list and updates only when apk upgrades it; those agents still need your API key or login.

## Terminal emulation core

**Decision:** alacritty_terminal for v0, shared by balaur and screen. It is pure Rust, mature and built by cargo alone, so no Zig toolchain is needed on the device. libghostty-vt replaces it the day kitty graphics (images, a browser in a pane) become a real need.

**Learn: what a terminal emulator does**

- **Two jobs, two parts** — the emulator decides what should be on screen; the renderer decides how to draw it. alacritty_terminal, like libghostty-vt, is only the first part, which is why balaur and screen can both use the same one.
- **Parser** — reads the byte stream from a program and separates plain text from escape sequences. The rules descend from the 1970s VT100 terminal and xterm.
- **Grid of cells** — the screen model: rows of cells, each holding a character, colours and attributes (bold, underline).
- **Primary and alternate screen** — full-screen apps like vim or agent TUIs switch to a separate alternate screen, and the shell's text returns when they quit.
- **Unicode width** — most characters fill one cell, CJK characters and most emoji fill two, and combining accents fill none. Getting this wrong is the commonest terminal bug.
- **Sixel** — an old DEC format for pixels, encoded as text with a limited palette.
- **Kitty graphics protocol** — the modern way to show images: full-colour PNG or raw pixels sent in chunks, placed at cells, layered above or below text. Terminal browsers and image viewers use it.
- **Kitty keyboard protocol** — reports keys without ambiguity (Ctrl+I and Tab are the same byte in the old scheme). Modern TUIs ask for it.

| Option | Language, maturity | Kitty graphics | For | Against | Verdict |
| --- | --- | --- | --- | --- | --- |
| libghostty-vt | Zig with a C API; Rust crate 0.2; extracted from Ghostty | Yes, complete since Ghostty 1.4 | Fuzzed parser from a widely used terminal; no libc dependency; also used by herdr-core | Young as a standalone library: the Rust crate (0.2.2, published from a third-party repo) declares its API unstable with breaking changes expected; building needs Zig. Its kitty graphics support only stores images and placements; screen still draws the pixels | When graphics become a real need |
| libvterm | C; Neovim's terminal library | No *(unverified)* | Small, very stable, easy to build | No images, so no browser or GUI-in-terminal | Fallback if alacritty_terminal falls short |
| libtsm | C; kmscon's state machine | No | Proven on bare consoles | Older feature set | No |
| alacritty_terminal | Rust; mature, the core of Alacritty | No; maintainers declined image protocols | Pure Rust, easy for the agent | Text only, permanently. The kitty keyboard encoding lives in the Alacritty app, not the library, so screen writes it *(unverified)* | **Choose for v0** |
| wezterm-term / termwiz | Rust; from WezTerm | Not in the published crate | Rich feature set | Not cleanly packaged as a library *(unverified)* | No |
| vte crate | Rust; Alacritty's parser only | — | Tiny, well tested | You write the whole screen model yourself | Learning only |
| vt100 crate | Rust; simple screen model | No | Easy to read | Misses many modern sequences | Tests and tools |

## screen: display and input

**Decision:** drm (drm-rs) with CPU-drawn dumb buffers for output. The keyboard design is evdev plus xkbcommon, with the virtual terminal's keyboard switched off (`K_OFF`), as kmscon does. Reading keymap-translated keys from the VT (`K_XLATE` or `K_UNICODE`) is allowed while screen holds the display, but it delivers no key releases and cannot tell apart many modifier combinations, so it cannot implement the kitty keyboard protocol that modern agent TUIs ask for. It is kept only as a throwaway bootstrap for the first QEMU days; if evdev has to wait, use `K_MEDIUMRAW` instead, which reports press and release for every key, and track modifiers in screen. With the VT keyboard off (or raw), the kernel no longer switches consoles on Ctrl+Alt+Fn *(unverified detail)*, so screen catches those keys itself and calls `VT_ACTIVATE`. If screen hangs, the keyboard is dead to everything else, so two escapes are kept: the supervisor puts the VT back into text mode with a working keyboard (`KD_TEXT`, `K_UNICODE`) whenever screen exits, and SysRq stays enabled as the last way out. Run as root in the VM and under seatd on real hardware. While screen runs as root, every change to it needs a human yes, like a change to balaur; once it runs as the normal user under seatd, the agent may change it alone.

**Learn: how pixels and keys reach programs**

- **Framebuffer** — a block of memory holding one colour value per pixel. The display hardware reads it many times a second and shows it.
- **DRM** — Direct Rendering Manager, the kernel subsystem for GPUs and displays. It appears as `/dev/dri/card0`.
- **KMS** — Kernel Mode Setting, the part of DRM that picks resolution and refresh rate and decides which buffer appears on which monitor. Its pieces: a connector (the port), a CRTC (the engine that scans a buffer out), planes and framebuffers.
- **Dumb buffer** — the simplest framebuffer kind, written by the CPU, supported by every DRM driver. That's why screen can work without any GPU driver.
- **Double buffering and page flips** — draw into a hidden buffer, then swap it in at the next screen refresh, so you never see a half-drawn frame (tearing). simpledrm has no real flip: it copies what changed into the firmware's framebuffer, so flipping between two buffers would copy the whole screen every frame *(unverified detail)*.
- **Damage (dirty rectangles)** — telling the kernel which rectangles of a buffer changed (`DRM_IOCTL_MODE_DIRTYFB`), so a driver like simpledrm copies only those.
- **simpledrm** — a generic kernel driver that reuses the framebuffer the firmware already set up. It gives you a picture on almost any UEFI machine with no GPU driver at all.
- **DRM master** — only one process at a time may control the display; screen must hand it back when you switch consoles.
- **GPU stack (Mesa, GBM, EGL, Vulkan)** — the hardware-acceleration path for 3D and fast video. We skip it in v0 and draw with the CPU.
- **evdev** — the kernel's input interface: each device appears as `/dev/input/eventN` and reports raw events such as "key 30 pressed" or "mouse moved 3 right".
- **Keycode, keysym, character** — the key's position, then its meaning under your layout and modifiers. xkbcommon does this mapping, for example turning a key into "ș" on a Romanian layout.
- **libinput** — the smarts above evdev: touchpad taps, palm rejection, pointer acceleration.
- **Seat and seatd** — a seat is one physical set of screen, keyboard and mouse. seatd hands a normal user access to it, so screen needn't run as root.
- **VT (virtual terminal)** — the kernel's text consoles behind Ctrl+Alt+F1…F6. The rescue getty lives on one of them.
- **SysRq** — key combinations the kernel itself answers, whatever programs are doing: Alt+SysRq+R takes the keyboard out of raw mode, Alt+SysRq+K kills every program on the current console. Alpine's kernel enables them.

### Display output

| Option | Maturity | For | Against | Verdict |
| --- | --- | --- | --- | --- |
| drm-rs (`drm` crate) | Mature; the DRM layer under Smithay, COSMIC and niri | Safe API; atomic and legacy modesetting; dumb buffers that always work | Dumb buffers are slow for full-screen video | **Choose** |
| linux-drm | Small, young | Pure Rust, no C libraries | Needs nightly Rust | No |
| fbdev (`/dev/fb0`) | Oldest, simplest | A plain memory map | Deprecated for new drivers; kernels keep it as emulation on top of DRM (Alpine's linux-lts still builds it), with no modesetting or damage reporting | No |
| GBM + EGL/Vulkan (Mesa) | Very mature | GPU speed for video and large images | Pulls in Mesa and GPU drivers | Later, behind a feature flag |

### Whole programs to learn from (or run instead)

| Program | What it is | Use for us |
| --- | --- | --- |
| kmscon | Mature C userspace console on DRM or fbdev, with xkb layouts; in Alpine edge/testing | Reference for VT and input handling (it sets the VT to `K_OFF` and reads evdev through xkbcommon). Not a free stand-in on our base: it hard-requires libudev (>= 172), so running it means eudev or a libudev shim |
| yaft-drm | C framebuffer terminal ported to DRM, with Sixel | Proof that a Chromium terminal browser runs on a bare console |
| opalterm | C DRM terminal multiplexer with tabs and splits, on libvterm | Closest existing analogue to screen |

### Input and seat

| Need | Lean choice | Heavily tested alternative | Trade-off |
| --- | --- | --- | --- |
| Devices | Raw evdev (`/dev/input/eventN`, which mdev creates); keyboard only, no mouse in v0. VT keyboard set to `K_OFF` while screen is active | libinput via the `input` crate | libinput gives proper touchpads and pointer acceleration, but needs libudev (mdevd + libudev-zero, or eudev). Start raw; switch on laptops |
| Keyboard layouts | xkbcommon crate (binds the C libxkbcommon), Romanian layout from xkeyboard-config | kbvm (pure Rust), once it matures | xkbcommon turns evdev keycodes into keysyms and characters with full modifier state, which the kitty keyboard protocol needs. The kernel console keymap (BusyBox loadkmap) stays only for the plain console and the bootstrap period |
| Bootstrap only | VT keyboard in `K_MEDIUMRAW`, modifiers tracked by screen | VT in `K_XLATE` / `K_UNICODE` | Translated modes give no key releases and ambiguous modifiers; use them for the first boot test at most |
| Seat and permissions | Run screen as root | seatd + libseat | Root is fine in the VM; seatd before real hardware |
| Console switching | Kernel VT API (`VT_SETMODE`, `VT_ACTIVATE`); screen handles Ctrl+Alt+Fn itself while the VT keyboard is off | — | screen must release the display on Ctrl+Alt+F2, so the rescue getty on tty2 stays reachable. If screen hangs, the supervisor restores the VT when it exits, and Alt+SysRq+R or +K is the last way out. Under seatd, switching goes through libseat |

## screen: text, rendering and images

**Decision:** fontdue, a small pure-Rust rasterizer, with no text shaping in v0. A terminal draws one glyph per cell, so shaping (ligatures, complex scripts) is the 20% we skip. Ship known font files and skip fontconfig entirely; FreeType + HarfBuzz stay the fallback if quality falls short.

**Learn: from a character to pixels**

- **Font file (TTF, OTF)** — a set of glyph outlines (curves) plus tables describing how to use them.
- **Glyph** — the drawn shape. One character can become one glyph, several, or share one with its neighbours.
- **Shaping** — turning a run of characters into positioned glyphs: ligatures such as `->` becoming an arrow, Arabic letters joining, emoji sequences combining into one picture. HarfBuzz and harfrust do this.
- **Rasterizing** — turning a glyph's curves into pixels at a given size. FreeType and swash do this.
- **Anti-aliasing and hinting** — anti-aliasing softens edges with partial pixels; hinting nudges outlines onto the pixel grid so small text stays sharp.
- **Glyph cache (atlas)** — rasterize each glyph once and reuse the pixels; a terminal draws the same few hundred glyphs over and over.
- **Fallback fonts** — when the main font lacks a character (an emoji, a Nerd Font icon), the next font in the list supplies it.
- **Damage tracking** — redraw only the cells that changed since the last frame; the main reason CPU rendering is fast enough.
- **Alpha blending** — mixing an image with transparency over what's beneath it, used to place kitty-graphics images over the text grid.

### Text

| Option | Maturity | For | Against | Verdict |
| --- | --- | --- | --- | --- |
| fontdue | Rust; version 0.9.4; the maintainer warns of limited time, so updates are slow but it isn't abandoned | Pure Rust, no_std, tiny and fast; parses fonts through ttf-parser | No shaping, no hinting, no colour emoji | **Choose** |
| FreeType + HarfBuzz | Decades; used by nearly every Linux desktop and console terminal | Best quality and script coverage | Two C libraries to build on musl | Fallback if fontdue looks wrong |
| fontconfig | Decades | Automatic font discovery and fallback | Complex configuration for a box with three fonts | No: hard-code font paths |
| swash | Rust; used by cosmic-text | Hinting, colour glyphs *(unverified)* | Slow development; its own peers have called it abandoned | No |
| harfrust | Rust port maintained by the HarfBuzz project | Pure-Rust shaping | Not needed for one glyph per cell | Only if ligatures or complex scripts become a real need |
| rustybuzz | Rust | Was the standard | Declared effectively dead by its author | No |

Character cell widths come from the terminal emulator, not the font code, so balaur, screen and every program agree on where each character sits.

**Fonts to ship:** one monospace text font, one symbols font (Nerd Font glyphs for agent TUIs) and a monochrome emoji font such as Noto Emoji, since fontdue draws outlines, not colour. CJK fonts are large; add them only when needed.

### Rendering

| Option | For | Against | Verdict |
| --- | --- | --- | --- |
| CPU into one dumb buffer, redrawing only changed cells and reporting them to the kernel as damage | No GPU stack at all; works on simpledrm and every driver; on simpledrm, damage means only the changed cells are copied to the screen | Full-screen images or video at 4K will be slow | **Choose** |
| tiny-skia for shapes | Mature 2D library in pure Rust | Not needed for a cell grid | Only for borders and rounded chrome |
| GPU via Mesa (EGL or Vulkan) | Fast for video and large images | Mesa and GPU drivers enter the base | Later, optional |

### Images (kitty graphics)

Not in v0. Once graphics become a real need: libghostty-vt stores images and their placements; screen draws them. libghostty-vt needs a PNG decoder installed before it accepts images (docs): use the `png` crate rather than the whole `image` crate. Alpha-blend each placement over the cells after text is drawn.

## Networking and time

**Decision:** Alpine's own defaults, ifupdown-ng with BusyBox udhcpc for addresses and wpa_supplicant for Wi-Fi, plus BusyBox ntpd for time. Networking is part of the base image, never something the agent installs, because the agent needs the network to work at all.

**Learn: from the cable to the internet**

- **Network interface** — the kernel's name for a network device: `eth0` (cable), `wlan0` (Wi-Fi), `lo` (loopback, the machine talking to itself).
- **Driver and firmware** — the driver is kernel code that speaks to the chip; firmware is a binary blob the chip itself runs, loaded from `/lib/firmware`. Wi-Fi almost always needs both.
- **Link** — the physical connection: a cable plugged in, or Wi-Fi associated with an access point.
- **WPA2/WPA3 and wpa_supplicant** — the Wi-Fi security handshake that proves you know the password. wpa_supplicant performs it and keeps the connection alive.
- **DHCP** — the machine asks the router "who am I?" and gets an IP address, a gateway and DNS servers. udhcpc is the client.
- **Default gateway** — the router that forwards everything not on the local network out to the internet.
- **DNS** — turns names like dl-cdn.alpinelinux.org into IP addresses; servers are listed in `/etc/resolv.conf`.
- **NTP (BusyBox ntpd)** — keeps the clock correct. HTTPS certificates are valid only for a date range, so a wrong clock breaks every secure connection.
- **CA certificates** — the list of authorities your machine trusts to vouch for websites; without it, no HTTPS connection can be verified.
- **Regulatory domain** — country rules for which Wi-Fi channels and power levels are allowed.
- **D-Bus** — a message bus desktop services use to talk to each other. Tools that require it (NetworkManager, iwd) drag it into the base, which is why we avoid them.

### Network management

Alpine installs ifupdown-ng as part of alpine-base and fully supports both wpa_supplicant and iwd for Wi-Fi (Alpine wiki).

| Option | For | Against | Verdict |
| --- | --- | --- | --- |
| ifupdown-ng + udhcpc | Already installed; one plain config file (`/etc/network/interfaces`) | Static config; no roaming logic of its own | **Choose** |
| wpa_supplicant | Decades-tested; standalone; scriptable through wpa_cli and its control socket | Terse config format | **Choose for Wi-Fi** |
| iwd | Modern, fast to connect | Needs a D-Bus daemon *(unverified)* | No: adds D-Bus to the base |
| dhcpcd | Mature, featureful DHCP client | Redundant next to udhcpc | Only if udhcpc falls short |
| NetworkManager | Handles everything automatically | D-Bus, udev and many dependencies | No |
| ConnMan | Lighter than NetworkManager | Still D-Bus | No |

### Time and trust

| Option | For | Against | Verdict |
| --- | --- | --- | --- |
| BusyBox ntpd | Already in the image; nothing to install | Basic; slower to correct a badly wrong clock *(unverified)* | **Choose** |
| chrony | Accurate; copes with sleeping machines and VMs | One more daemon | Only if ntpd falls short in use |
| ntpd-rs | Rust; Ubuntu is adopting it | One more daemon | No |
| ca-certificates | Required for the system's HTTPS (apk, git); balaur's ureq can bundle its own roots instead *(unverified detail)* | — | Always installed |

### Hardware extras in the image

- `wireless-regdb`, so Wi-Fi uses the channels legal in Romania.
- Firmware for the Wi-Fi and Ethernet chips of the machines you own.
- USB tethering drivers (`cdc_ether`, `cdc_ncm`, `rndis_host`): no firmware needed, the day-one way online when Wi-Fi isn't working yet.
- **NVIDIA RTX 5060 Ti (Blackwell):** runs on simpledrm, the kernel's generic driver that reuses the framebuffer UEFI already set up. That is all screen needs: a picture it can draw into with the CPU. We do not build NVIDIA's open kernel modules (Alpine doesn't package them for its kernel, so it would break the base rule), and NVIDIA's GL, Vulkan and CUDA userspace is closed and glibc-only anyway. Limits of simpledrm: the resolution is whatever the firmware picked, there is no mode switching or refresh-rate control, only the output the firmware lit up works, and there is no GPU acceleration. Nouveau, which ships in Alpine's kernel, may gain Blackwell display support with `linux-firmware-nvidia` *(unverified)*; if it does, it is allowed under the base rule and can be tried. If nouveau loads and breaks the picture, keep it from loading with a modprobe blacklist entry. The development VM uses the same mechanism: `blacklist bochs` in `/etc/modprobe.d/` stops QEMU's own display driver from replacing simpledrm, so screen is developed on the driver the real PC uses. It works because mdev loads drivers with `modprobe -b`, which honours blacklists.
- Wi-Fi passwords live in `/etc/wpa_supplicant/wpa_supplicant.conf`, mode 600, outside the git-tracked config.

## Self-evolution, updates and rollback

**Decision:** one git repository holds the whole system definition (balaur and screen source, an allowlist of `/etc` files, Alpine's package list `/etc/apk/world`), the agent builds on the device, and a small supervisor swaps binaries with an automatic fallback. Whole-system snapshots come from qcow2 in the VM. On the first real hardware, rollback is A/B binaries plus the git-tracked `/etc` and package list. The kernel is pinned in `/etc/apk/world`, so it changes only on purpose, and the stock Alpine USB stick is the rescue boot; btrfs snapshots are deferred until that proves insufficient, because Alpine's btrfs support stops at installing to it. The repository lives in balaur's home and belongs to the balaur user; a small script copies the allowlisted `/etc` files into it. Secrets and root-only files (`/etc/shadow`, SSH host keys, `wpa_supplicant.conf`) are never on the list. A fresh install takes one line at the stock ISO's prompt: `setup-alpine -f <URL>/install.sh` runs `install/install.sh`, which calls Alpine's own setup-* tools, takes the whole internal disk after one confirmation, preinstalls the build tools and creates one admin user, `balaur`, with a preset password the agent asks the person to change. The same line installs the VM and a PC booted from the stock ISO on a USB stick; we don't build our own ISO.

**Learn: making change safe**

- **Mutable vs immutable system** — a mutable system is changed in place, package by package (Alpine, Debian). An immutable one swaps whole tested versions and never edits the running one (NixOS, Fedora CoreOS).
- **A/B scheme** — keep two copies, the current and the new. Switch to the new; if it fails, switch back. Phones and car firmware update this way.
- **Health check** — a test that a new version actually works (it starts, draws, answers on its socket) before you trust it.
- **Atomic change** — one that either fully happens or not at all, never half-applied. Renaming a file over another is atomic on Linux, which is how binaries get swapped safely.
- **Snapshot (copy-on-write)** — btrfs and qcow2 can freeze the whole disk's state in an instant, because the snapshot shares unchanged data and only new writes take space.
- **Declarative vs imperative configuration** — imperative is a list of commands that got you here; declarative is a description of the end state the system rebuilds itself to match. Git-tracking chosen `/etc` files and `/etc/apk/world` moves Alpine a step toward declarative.
- **Allowlist** — an explicit list of what is allowed in; everything else stays out. Safer than a blocklist for `/etc`, where a new secret file would otherwise be committed by default.
- **Boot fallback** — a way to start the machine when the installed kernel or system won't boot. Many distributions keep the previous kernel in the boot menu. Alpine names its kernel files without a version (`vmlinuz-lts`, `initramfs-lts`), so an upgrade replaces the old kernel and its modules; our fallback is the stock Alpine USB stick, a complete live system that can mount and repair the disk.
- **Version pin** — `linux-lts=7.3.7-r1` in `/etc/apk/world` holds the package at that version; `apk upgrade` leaves it alone until someone changes the pin.
- **Answer file** — a list of answers for an installer's questions, so the same install can be repeated without typing. Alpine's `setup-alpine -f` reads one from a file or URL; `setup-alpine -c` writes a template. It is a shell script of plain assignments, run as root.
- **apkovl (overlay)** — a `.apkovl.tar.gz` archive of configuration files that Alpine's initramfs lays over the live system at boot. It is the mechanism behind lbu. It configures only the live system in RAM, never the disk you install to.
- **lbu package** — the archive of the live system's changed `/etc`, plus any path added with `lbu add`, that `setup-disk` unpacks onto the installed disk. Anything outside `/etc`, such as a home folder, must be added first or it stays behind.
- **tiny-cloud and cidata** — Alpine's small cloud-init. The stock ISO runs it when a volume labelled `cidata` is attached, so its user-data can start an install with no typing at all.

### Mechanisms

| Option | Maturity | For | Against | Verdict |
| --- | --- | --- | --- | --- |
| git repo of the system | Decades | Every change is reviewable, diffable and revertible; agents are fluent in git | Covers files, not running state; only allowlisted `/etc` files, so secrets and root-only files stay out | **Choose** |
| A/B binaries + health-check supervisor (OpenRC runs the supervisor; the supervisor runs screen) | Our own, about a page of shell | Bad build of screen rolls back in seconds; sessions survive in balaur | We write and test it | **Choose** |
| qcow2 snapshots | Mature (QEMU) | Instant whole-machine undo while in the VM | VM only | **Choose in the VM** |
| btrfs snapshots of the root | Mature filesystem feature; a supported Alpine install option (`ROOTFS=btrfs setup-disk`) | Whole-system undo on real hardware | Alpine's installer makes a flat btrfs with no subvolumes. The subvolume layout, `rootflags=subvol=`, a bootloader entry per snapshot, and (on manual installs) the btrfs feature in mkinitfs are all ours to write, or the system may not boot. The ready-made apk-snap + snapper hook exists only in edge/testing; don't depend on it | Deferred: add only if A/B binaries + git miss a real failure |
| Alpine lbu (diskless mode) | Alpine-native | System runs from RAM; changes persist only after `lbu commit`, a natural try-then-keep | Unusual workflow for development | Worth an experiment |
| RAUC A/B images | Industrial | Signed, atomic whole-image updates | Needs an image build host; fights on-device evolution | No: we evolve on the device, on Alpine as shipped |
| NixOS generations | Mature | Best rollback of all | Different base distribution | Not with Alpine |
| Stock ISO + setup-alpine answer file | Alpine-native | One small git-tracked file; the ISO stays as shipped | Still asks for root's password, or leaves it empty with `-e`; `setup-user` never sets the user's password; NTP is skipped under kvm-clock; `ERASE_DISKS` inside the file is ignored (it must be an exported variable) | No: tried and replaced |
| Stock ISO + install script calling Alpine's setup-* tools | Alpine's own tools, in setup-alpine's order | One line at the live prompt (`setup-alpine -f <URL>` fetches and runs it); the whole internal disk after one confirmation, never the mounted USB stick; a preset admin user with root locked; the build tools reach the disk through the live `/etc/apk/world`; balaur's source is cloned into the home folder, and a `balaur` command builds it on the disk the first time it is typed | We keep about 150 lines of shell in step with setup-alpine's sequence; running a script as an answer file relies on setup-alpine sourcing it, which is undocumented | **Choose** |
| Stock ISO + tiny-cloud seed (`cidata`) | Alpine-native since 3.18 | No typing at all: user-data can run the same script | A second volume to make; called experimental | Later: hands-off VM installs |
| Stock ISO + apkovl on boot media | Alpine-native | Configures the live system with no network | Configures only the live system in RAM, not the target disk; the stock ISO stick is read-only, so the overlay needs a second device | No: the install script does the same with less |
| Pinned kernel + the Alpine USB stick as rescue | Alpine-native | `apk upgrade` never replaces the kernel by surprise; kernel upgrades are tried in the VM first; the stock ISO on a stick boots any time | No fallback in the boot menu: a bad kernel means booting the stick | **Choose** |
| A copy of the previous kernel with its own boot entry | Our own script | Fallback straight from the boot menu | apk removes the old modules on upgrade, so the copy must include `/lib/modules/<version>`; custom code wrapped around Alpine's upgrade | No: the USB stick covers it |
| Custom ISO (Alpine's mkimage.sh with our profile) | Alpine's own tool *(unverified detail)* | Fully offline install with our packages and firmware | An image build step; repackages Alpine's ISO, against the as-shipped rule | No, unless offline installs become a real need |

### The change loop the agent follows

1. Commit the current state, so there is a known-good point.
2. Edit source or config, then build on the device with `cargo build --release`. The binary lands in `target/x86_64-alpine-linux-musl/release/` (see `.cargo/config.toml`).
3. Install the new binary beside the old one (`screen.next` next to `screen`), never over it.
4. The supervisor starts the new binary; if it exits or fails its health check within 10 seconds, the old one starts again.
5. On success the supervisor promotes it with two renames: `screen` becomes `screen.prev`, then `screen.next` becomes `screen`. If the promoted binary crashes later, the supervisor starts `screen.prev` and reports it.
6. Keep the change with a commit on success; `git revert` and report on failure.

### Guardrails

- Never change balaur and screen in the same step. balaur changes, every new package, and screen changes while screen runs as root need a human yes.
- The kernel stays pinned in `/etc/apk/world`. A kernel or firmware upgrade is deliberate, needs a human yes and is tried in the VM first; the Alpine USB stick stays at hand as the rescue boot.
- A plain getty on tty2 and a serial console are never touched by the agent.
- Secrets (Wi-Fi passwords, API keys) live outside the repository.

## Language and agent runtimes

**Decision:** Rust for both programs. Every library chosen above has a Rust binding or is written in Rust, and memory safety matters in a root process that an agent edits. We build with the rustc Alpine ships, whose target is `x86_64-alpine-linux-musl`, and link every binary statically (`+crt-static`, set once in the repository's `.cargo/config.toml`, which also names the target so proc-macros such as serde's derive still build). Alpine's rustc links dynamically by default. Static linking means a new `screen.next` depends on the kernel alone, so an `apk upgrade` between builds can't break the A/B swap. "Rust" does not mean "cargo alone": ring (under rustls) and libxkbcommon contain C, so the device always carries a C compiler (`build-base`) next to rustc. screen's static build links `libxkbcommon-static`, which Alpine packages; that the xkbcommon crate links it statically without extra work is *(unverified)*.

**Learn: building software for this OS**

- **Toolchain** — the compiler, linker and build tool together. For Rust: rustc, a linker and cargo.
- **Target triple** — the name for "which CPU, which OS, which libc" a binary is built for. Ours is `x86_64-alpine-linux-musl`, Alpine's own name for x86-64 Linux with musl and the only one its rustc carries. Upstream's `x86_64-unknown-linux-musl` would need rustup, which the as-shipped rule rules out.
- **crt-static** — the Rust flag that links the C library (musl) into the binary instead of loading it at start. On, the result is a "static-pie": a self-contained binary that can still be loaded at a random address.
- **Crate** — a Rust package. cargo downloads crates, builds them and links them into your binary.
- **FFI and bindings** — FFI (foreign function interface) is how Rust calls code written in C or Zig. A binding crate wraps such a library so it feels like Rust, but the C code still has to be built and linked.
- **"Pure Rust"** — a crate with no C underneath: it builds with cargo alone and links statically without surprises.
- **cgo** — Go's equivalent of FFI. Using it gives up Go's simple cross-compiling and static builds.
- **Memory safety** — the compiler prevents whole classes of bugs (use-after-free, buffer overflows) that cause most crashes and security holes in C. It matters more when an agent writes the code.
- **Agent runtime** — the coding agent is just a program: a binary that needs a shell, network access, a writable home directory and an API key.

### Implementation language

| Option | For | Against | Verdict |
| --- | --- | --- | --- |
| Rust | drm-rs, xkbcommon and alacritty_terminal crates all exist; static musl builds with one flag; herdr-core is a Rust reference; agents write it well | Slow builds on small machines; steeper for you than Go | **Choose** |
| Go | You are learning it; quickest to write; static binaries; mature PTY package (creack/pty); libghostty Go bindings exist | libghostty and xkbcommon need cgo, losing Go's easy static builds; thinner DRM and input libraries *(unverified)* | Viable for balaur alone, not for screen |
| C# with NativeAOT | Your strongest language | Large toolchain; little DRM or input ecosystem *(unverified)* | No |
| Zig | libghostty's native language; small binaries | Young language, still changing; agents less fluent | No |
| C | Every reference program (kmscon, yaft-drm, opalterm) is C | Memory bugs in a root process the agent rewrites | No |

### Agent runtimes on musl

| Agent | Runs on Alpine? | Needs | Source |
| --- | --- | --- | --- |
| Claude Code | Yes: native linux-x64-musl and linux-arm64-musl builds, no Node at runtime, Alpine 3.19+ supported; signed apk repository (stable and latest channels) | bash or zsh (BusyBox ash is not enough); 4 GB+ RAM documented minimum; no gcompat, libstdc++ or separate ripgrep listed. Install from the apk repository so apk, not a self-updater, owns it | setup docs |
| Codex | Yes: static-pie musl binaries for x86_64 and aarch64; the Linux release binaries are musl-only | Large: about 111 MB compressed, roughly 290 MB unpacked | openai/codex |
| Others (pi, opencode) | Not checked | — | — |

Neither agent needs gcompat or a glibc layer, so none is in v0. The tools agents call (npm native modules, downloaded CLIs) can still be glibc-only; if a specific one bites, add gcompat or a small glibc chroot for that tool then, rather than changing the base.

### Going Rust-only

**Recommendation:** Rust-first, not Rust-only. Everything we write is Rust, and most libraries inside balaur and screen are pure Rust in v0; the exceptions are ring (TLS crypto, C and assembly) and libxkbcommon (keyboard layouts, C). The base system (kernel, musl, BusyBox, wpa_supplicant) stays as it is: the agent doesn't edit it, and it is decades-tested.

The real reasons to prefer Rust are one toolchain for the agent, trivial static builds and memory safety, not fashion. Ubuntu is replacing core tools for the same reasons: uutils coreutils and sudo-rs became defaults in 25.10, and ntpd-rs is planned to replace chrony (JetBrains, It's FOSS).

| Piece | Today's choice | Pure-Rust alternative | Cost of switching | Verdict |
| --- | --- | --- | --- | --- |
| PTYs, protocol, files, DRM, evdev, PNG, text | Already pure Rust | — | — | Rust |
| TLS crypto | ring (C and assembly, under rustls) | None mature; aws-lc-rs is also C | — | Keep ring; it is rustls's default and the likeliest to build |
| Terminal emulation | alacritty_terminal (pure Rust) | — | Moving to libghostty-vt for kitty graphics would bring Zig into the build | Rust in v0; libghostty-vt only when graphics are needed |
| Keyboard layouts | libxkbcommon (C), via the xkbcommon crate | kbvm, xkbcommon-rs | Both young; xkbcommon-rs has a single unstable release | xkbcommon in v0; kbvm once it matures |
| Time sync | BusyBox ntpd | ntpd-rs | Small; check it is packaged for Alpine *(unverified)* | No: BusyBox ntpd is enough |
| Core commands | BusyBox | uutils coreutils | Larger than BusyBox | Not for a minimal base |
| libc, init, device manager, DHCP, Wi-Fi | musl, BusyBox, wpa_supplicant | No mature replacement known | — | Keep |
| Kernel | Linux (C, with some Rust drivers) | Redox OS is all-Rust but is not Linux | A different OS | No |

## Recommended stack v0 and open decisions

v0 comes in two steps: first balaur on the plain console with no screen, then screen. The display, input and text rows apply to the second step.

| Layer | v0 choice | Proven fallback |
| --- | --- | --- |
| Base | Alpine Linux (musl) | Debian minbase (glibc) |
| Install | Stock ISO + `install/install.sh` (one line at the live prompt) | A tiny-cloud `cidata` seed running the same script |
| Init and supervision | BusyBox init + OpenRC | runit |
| Device manager | mdev | mdevd, then eudev |
| Agent and sessions | balaur, a pi-style agent with its own PTY runtime (Rust, ours) | tmux |
| Terminal emulation | alacritty_terminal | libghostty-vt, when graphics are needed |
| Display | drm-rs dumb buffers, CPU drawn | The plain Linux console (fbcon on simpledrm), already in the kernel |
| Input | evdev + xkbcommon, VT keyboard off (VT `K_MEDIUMRAW` only as a bootstrap) | libinput (needs mdevd + libudev-zero or eudev) |
| Text | fontdue, shipped fonts, no shaping | FreeType + HarfBuzz |
| Images | None in v0; kitty graphics via libghostty-vt later | — |
| Network | ifupdown-ng, udhcpc, wpa_supplicant | dhcpcd |
| Time | BusyBox ntpd | chrony |
| Rollback | git + A/B binaries + pinned kernel, with the Alpine USB stick as rescue; qcow2 snapshots in the VM | btrfs subvolume snapshots (manual setup), or Alpine lbu diskless mode |
| Language | Rust | Go for balaur only |
| Sub-agents | balaur's own sub-agents; Claude Code (apk repository) or Codex installed on demand | — |
| Model providers | Any server that speaks OpenAI-style Chat Completions, described in a file the person writes | A translating proxy (LiteLLM) for a server that doesn't |

### Open decisions

- [ ] **Text:** fontdue or FreeType + HarfBuzz — decide after the first render test in the VM.
- [ ] **Input:** raw evdev or libinput for the pointer — decide when moving onto a laptop with a touchpad. (Keyboard is settled: evdev + xkbcommon.)
- [ ] **Rollback on real hardware:** start with A/B binaries + git; add btrfs snapshots (written-down manual layout) or Alpine diskless mode only if that misses a real failure.
- [ ] **NVIDIA desktop:** confirm simpledrm gives a usable picture on the RTX 5060 Ti at the firmware's resolution. Optionally test whether Alpine's nouveau drives the display. (Alpine's linux-lts does have simpledrm: the development VM runs on it.)
- [x] **Default provider:** none. The first run on the console asks for a URL, an API key and a model, tests them with a short prompt, and writes an ordinary provider file; `balaur --setup` asks again. A small local starter model was researched and deferred (`reports/`, kept outside the repository).
- [ ] **Compaction:** self-hosted models often have much smaller context windows than hosted ones. Build compaction, as an extension if the hooks allow it, when a real session first runs out of context.
- [ ] **tmux:** keep it installed long-term, or remove it once balaur is stable.
- [ ] **openssh:** the installer adds it only when given a key (the VM gets one), with password logins off. Keep it on the device too (remote access, screen over SSH), or keep it VM-only.

## Adversarial review, Dec 7, 2026

A multi-source review checked whether each choice is the most minimal option that still works. Nothing was run on Alpine; conclusions come from docs and source reading.

**Changes made from it:** keyboard input moved to evdev + xkbcommon (VT input only as a bootstrap); the RTX 5060 Ti moved to simpledrm (no NVIDIA module build, per the Alpine-as-shipped rule); the "cargo alone" claim removed and build-base added; btrfs deferred behind A/B binaries + git; gcompat dropped from v0 and Claude Code installed from its apk repository; balaur starts with bash as its only tool.

**Confirmed:** alacritty_terminal over libghostty-vt for v0; a custom screen over kmscon on an mdev base.

**Not yet checked (neither confirmed nor refuted):** Alpine against the other bases, OpenRC supervise-daemon, mdev + libudev-zero; all of networking and time (wpa_supplicant vs iwd, BusyBox ntpd with a badly wrong clock); fontdue, drm-rs, rustix, alacritty_terminal's API stability and kitty keyboard support; the RAM, disk and time cost of on-device `cargo build --release`; Alpine diskless mode, etckeeper, seatd.

## Adversarial review, Dec 8, 2026

A second review, by an agent that had not seen the reasoning behind the plan, read the repository and checked claims against the development VM and the Alpine 3.25 ISO (kernel config, alpine-conf scripts).

**Changes made from it:** static builds name their target so proc-macros still build; the VM blacklists bochs and runs on simpledrm; screen changes need a human yes while screen runs as root; the kernel is pinned, with the Alpine USB stick as the rescue boot; balaur's bash tool runs one subprocess per command; screen keeps a way out when it holds the keyboard and hangs; screen draws into one buffer and reports damage; the A/B promotion and a versioned screen protocol are written down; `/etc` is tracked by allowlist; stale libghostty-vt and kmscon mentions, the fbdev claim and the package table are corrected.

**Confirmed:** Alpine's linux-lts has simpledrm, fbdev emulation and SysRq.

**Fixed by the new installer:** the answer file left its user without a password, `NTPOPTS` did nothing under kvm-clock, the `input` group let the user read every keystroke, and `known_hosts` went stale after a reinstall.

**Removed after it:** the Herdr cockpit, a desktop dashboard for the VM. It was more than this stage needs, and development moves inside the VM, where balaur takes over.

## Sources

- NVIDIA open kernel modules README (595.84); Alpine wiki: NVIDIA and Btrfs
- mini-swe-agent repository; pi coding agent write-up (Mario Zechner)
- ioctl_kd(2) man page; kmscon repository
- libghostty-vt crate docs; ureq crate docs
- herdr-core repository
- Alpine wiki: Device Manager and Configure Networking
- libghostty-vt kitty graphics API and Ghostty 1.4 release notes
- Kitty graphics support by terminal library
- drm-rs and Smithay dumb-buffer example
- HarfRust and rustybuzz deprecation
- yaft-drm, opalterm
- Claude Code setup, openai/codex
- Alpine 3.25 `setup-alpine` (`-c`, `-f` with a URL), `setup-disk` (`ERASE_DISKS`) and `initramfs-init` (`apkovl`), read on the installed development VM
- Deep research on easy Alpine installs, Dec 8, 2026: alpine-conf `setup-alpine.in`, `setup-disk.in` (`ERASE_DISKS`, `lbu package`, world on the target), `setup-user.in`; mkinitfs `initramfs-init.in` (apkovl, tiny-cloud); Alpine wiki "Using an answerfile with setup-alpine"; ncopa's tiny-cloud install example on alpine-devel
- Development VM, Dec 8, 2026: a full install with the one line, then a boot from disk; on the live ISO, BusyBox `wget` fetched an HTTPS page through `ssl_client`
- A throwaway VM (4 vCPUs, 4 GB), Dec 8, 2026: the one-line install with the source clone took 141 s including the reboot; on the installed disk the first `balaur` downloaded its crates and built in 66 s, then printed the provider setup; the second start was instant
- Deep research on minimal extensible agent harnesses, Dec 8, 2026: pi extensions docs (0.73.1 and 1.x), DeepSeek Harness (github.com/deepseek-ai/deepseek-harness), mini-swe-agent, Claude Code hooks and plugins reference, Codex hooks, MCP 2026-07-28 stdio transport. Refuted there: that mini-swe-agent's core is about 100 lines with bash as its only tool
- Mistral docs, Dec 8, 2026: the chat completions endpoint (tools, `finish_reason` values, thinking chunks, arguments sent whole, `data: [DONE]`), the variations balaur's stream parser accepts
- balaur against a fake Chat Completions server in the VM, Dec 8, 2026: request shape, a profile's `extra` fields, no `authorization` header without a key, `reasoning_content` sent back with its message, tool results, and resuming a session. Fault injection on the same server: SSE comments, usage chunks, a mid-stream error, `[DONE]` without a finish, an unknown finish, calls without `index`, a signature and `reasoning_details` sent back, thinking chunks, `retry-after` as a fraction, a date, milliseconds and 3600 s, a quota 429, a repeated 500, stalls before and during a reply, a context-full 400, and switching to a strict server and to one that wants `reasoning_content` on every turn
- Deep research on a vendor-agnostic model layer, Dec 8, 2026: DeepSeek's thinking-mode guide (api-docs.deepseek.com/guides/thinking_mode, `reasoning_content` must go back during tool calls), Gemini thought signatures, ureq 3.6 `config.rs` (no timeouts by default), openai-python's retry rules, llama.cpp server README (pings while reading a prompt, default port 9931). Report kept outside the repository
- Development VM: linux-lts has `CONFIG_FB=y`, `CONFIG_FB_EFI=y`, `CONFIG_DRM_FBDEV_EMULATION=y`
- Adversarial review of the repository, Dec 8, 2026 (alpine-conf, mdev-conf and the kernel config read from the Alpine 3.25 ISO)
- Development VM: `/proc/sys/kernel/sysrq` is 1 and linux-lts has `CONFIG_MAGIC_SYSRQ_DEFAULT_ENABLE=0x1`
- Development VM: `/boot` holds unversioned `vmlinuz-lts` and `initramfs-lts`; `apk add --simulate linux-lts=7.3.7-r1` accepts the pin; Alpine 3.25 packages only the `linux-lts` and `linux-virt` kernels
- Development VM on Alpine 3.25 linux-lts 7.3.7: with bochs blacklisted, `/sys/class/drm/card0` is `simple-framebuffer`; `/etc/mdev.conf` loads modules with `modprobe -q -b`
- Alpine 3.25 rust 1.100.1 on the development VM: host target `x86_64-alpine-linux-musl`, dynamic by default, `static-pie linked` with `+crt-static` (test builds); `apk search` lists `libxkbcommon-static`
