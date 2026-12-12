# Balaur OS — the words

A glossary for a reader new to operating-system internals. [PLAN.md](PLAN.md) and
[ROADMAP.md](ROADMAP.md) use these terms without explaining them; this file is where
each is defined, grouped by the part of the system it belongs to. It is on the device
with the rest of the source (`~/balaur-os/LEARN.md`), so balaur can read it to you.

## Distributions, libc, init and devices

- **Kernel vs distribution** — "Linux" is only the kernel. A distribution adds the userspace programs, a package manager and default settings around it.
- **Userspace** — everything that runs outside the kernel: the shell, tools, daemons, your apps.
- **libc (glibc vs musl)** — the C library almost every program calls to open files, allocate memory or use the network. glibc is the large standard one (Debian, Ubuntu); musl is small and simple (Alpine). A program built against one usually won't run on the other.
- **Static vs dynamic linking** — a static binary carries its libraries inside it and runs almost anywhere; a dynamic one loads them from the system at start.
- **BusyBox** — one small binary that acts as hundreds of Unix commands: sh, ls, mount, init, mdev, udhcpc and more.
- **Package manager** — installs and removes software and its dependencies. On Alpine, `/etc/apk/world` lists only what you asked for, so it doubles as the system's shopping list.
- **init / PID 1** — the first process the kernel starts. Every other process descends from it; if it dies, the kernel panics.
- **`/etc/local.d`** — a folder of scripts that OpenRC's `local` service runs as root: each `*.start` file at the end of the boot, each `*.stop` file at shutdown. It is the stock way to run one thing at boot without writing a service. Balaur OS starts the head balaur from `/etc/local.d/balaur.start`.
- **Daemon and supervisor** — a daemon is a background program with no terminal. A supervisor watches daemons and restarts them when they crash.
- **Device manager** — when hardware appears, the kernel sends an event (a "uevent"). The device manager reacts: creates the file in `/dev`, sets permissions, loads the driver and its firmware.
- **`/dev`, `/sys`, `/proc`** — virtual filesystems: devices as files, hardware details, and running processes, all readable with ordinary file tools.
- **World file** — `/etc/apk/world`, the list of packages you asked for. apk works out the rest. It is the closest thing Alpine has to a description of the whole system.
- **Drop-in folder** — a folder such as `/etc/doas.d/` or `/etc/profile.d/` where each file adds settings, so that nobody has to edit a file a package owns. Balaur's own settings are files named `balaur*` in such folders.
- **/usr merge** — `/bin`, `/sbin` and `/lib` becoming links into `/usr`, so each program has one place. Alpine is moving every system to it; the installer opts in.

## Users, root and what the kernel enforces

- **uid** — the number the kernel uses to tell users apart. The kernel enforces permissions between different uids, and nothing between two programs running under the same one. balaur and your own shell share a uid, so the kernel sees them as the same person.
- **root** — uid 0, the user the kernel lets do anything.
- **wheel** — the traditional Unix group for administrators.
- **doas** — Alpine's small replacement for sudo: it runs one command as root if a rule in `/etc/doas.d/` permits it, after asking for your password. With the word `persist` in the rule it stops asking for a few minutes; Balaur OS removes that word.
- **Boundary** — something that holds whatever a program tries: file ownership, a password the program can't type, a sandbox. A filter that reads a command's text and guesses what it does is not one.
- **Sandbox** — the kernel limiting what one process can see and write, whatever text it was started with. `bubblewrap` and Landlock are the Linux tools for it.

## Agents, tools and terminals

- **Harness** — the program around the model: the loop, the tools, the session, the interface. pi, Claude Code and balaur are all harnesses.
- **Agent loop** — send the conversation and the list of tools to the model; it answers with text or tool calls; the harness runs the tools, adds the results and asks again, until the model answers without calling a tool.
- **Tool call** — a structured request the model emits (a tool name plus JSON arguments), which the harness executes on its behalf.
- **System prompt** — the standing instructions sent with every request. Short prompts leave more room for the actual work.
- **Context window and compaction** — the model can read only so many tokens at once. Compaction replaces older turns with a summary so long tasks can continue.
- **Streaming (SSE)** — the model's reply arrives piece by piece over one HTTP response, so you see it as it's written.
- **Extension** — a capability added without touching the core. In balaur, a folder holding a tool (an executable plus a JSON description of its inputs), hooks, prompt text, or a renderer.
- **Hook** — a program the harness runs at a fixed moment (before a tool call, after it, when a prompt arrives, when the model stops). It reads the event as JSON and can allow, deny or change what happens next. Exit code 2 means "block".
- **Fail closed** — when a safety check breaks, the safe outcome wins: a permission hook that crashes blocks the call instead of letting it through.
- **Wire protocol** — the format of requests and replies on the network. balaur speaks one: OpenAI-style Chat Completions, which self-hosted servers (llama.cpp, vLLM, Ollama) and many hosted services speak. A server that speaks another can sit behind a translating proxy such as LiteLLM.
- **Provider** — where a model comes from: a hosted service, or a server you run yourself. In balaur a provider is only a JSON file (base URL, model, where the key lives), written by the first-run setup or by hand; none is built in, so adding one never means code. `/model` at balaur's prompt changes to another one, or to another model of the same server, in the middle of a conversation.
- **Prompt cache** — a server can skip re-reading the start of a request it has already seen. balaur keeps the system prompt and tool list identical between requests until an extension changes, so the cache keeps working.
- **Reasoning** — text some models write before they answer ("thinking"). Each server streams it in its own field, and several want it sent back with the reply so the model can carry on a tool loop.
- **Prefill** — the model reading the whole prompt before it writes the first word. On a CPU it can take minutes for a long conversation, which is why balaur waits through long silences and why the prompt cache matters.
- **Skill** — a markdown file of instructions the agent loads when a task calls for it.
- **Renderer (balaur)** — an extension's program that draws the chat: it gets the model's reply, tool calls and results as JSON lines and prints them styled, and a whole conversation when balaur shows one again. balaur lets through only styles and colours, so a renderer can add to the screen and never change what is already on it.
- **SGR (Select Graphic Rendition)** — the escape code that sets how the next text looks: `ESC [ 1 ; 36 m` is bold and cyan, `ESC [ 0 m` ends every style. It moves nothing, which is why balaur can let a renderer use it.
- **Head balaur** — the one balaur the person talks to, in the tmux session `balaur`. It starts at boot and keeps running when the person leaves with Ctrl+D. Typing `balaur` on any terminal joins it. The sub-agents it starts each run in their own tmux session with their own log.
- **Fail open** — the opposite of fail closed: when the check itself breaks, the call goes through.
- **Process group** — a set of processes the terminal treats as one job. balaur starts each command in its own, so one signal reaches the command and everything it started.
- **Foreground and job control** — a terminal has one foreground process group. Only that group may read the keyboard or change the terminal's settings (the kernel stops any other that tries), and Ctrl+C goes to it alone. Handing that role to a command and taking it back is job control: shells do it for every command, and so does balaur.
- **Signal** — a short message the kernel delivers to a process: SIGINT (Ctrl+C), SIGKILL (die now), SIGTTOU (stopped for touching a terminal from the background).
- **A/B** — keeping the old version of a program beside the new one, so there is always something to fall back to.

## Networking and time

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

## Making change safe

- **Mutable vs immutable system** — a mutable system is changed in place, package by package (Alpine, Debian). An immutable one swaps whole tested versions and never edits the running one (NixOS, Fedora CoreOS).
- **A/B scheme** — keep two copies, the current and the new. Switch to the new; if it fails, switch back. Phones and car firmware update this way.
- **Health check** — a test that a new version actually works (it starts, draws, answers on its socket) before you trust it.
- **Atomic change** — one that either fully happens or not at all, never half-applied. Renaming a file over another is atomic on Linux, which is how binaries get swapped safely.
- **Snapshot (copy-on-write)** — btrfs and qcow2 can freeze the whole disk's state in an instant, because the snapshot shares unchanged data and only new writes take space.
- **Declarative vs imperative configuration** — imperative is a list of commands that got you here; declarative is a description of the end state the system rebuilds itself to match. Git-tracking chosen `/etc` files and `/etc/apk/world` moves Alpine a step toward declarative.
- **Boot fallback** — a way to start the machine when the installed kernel or system won't boot. Many distributions keep the previous kernel in the boot menu. Alpine names its kernel files without a version (`vmlinuz-lts`, `initramfs-lts`), so an upgrade replaces the old kernel and its modules; our fallback is the stock Alpine USB stick, a complete live system that can mount and repair the disk.
- **Answer file** — a list of answers for an installer's questions, so the same install can be repeated without typing. Alpine's `setup-alpine -f` reads one from a file or URL; `setup-alpine -c` writes a template. It is a shell script of plain assignments, run as root.
- **apkovl (overlay)** — a `.apkovl.tar.gz` archive of configuration files that Alpine's initramfs lays over the live system at boot. It is the mechanism behind lbu. It configures only the live system in RAM, never the disk you install to.
- **lbu package** — the archive of the live system's changed `/etc`, plus any path added with `lbu add`, that `setup-disk` unpacks onto the installed disk. Anything outside `/etc`, such as a home folder, must be added first or it stays behind.
- **tiny-cloud and cidata** — Alpine's small cloud-init. The stock ISO runs it when a volume labelled `cidata` is attached, so its user-data can start an install with no typing at all.
- **etckeeper** — a tool that turns `/etc` into a git repository and commits it before and after every package operation. Because the repository is `/etc` itself, reverting a commit changes the running system's configuration. It holds `/etc/shadow`, so only root can read it and it must never be pushed anywhere.
- **Package cache** — the folder where apk keeps the package files it downloaded. With `/etc/apk/cache` linked to a folder on disk, the version from before an upgrade is still there to install again.
- **Version pin** — `name=version` in the world file holds a package at exactly that version; `name~7.3` holds it to a series. An exact pin stops working when the mirrors no longer carry that build, which is why Balaur OS pins nothing and asks a person before a kernel upgrade.

## Building software for this OS

- **Toolchain** — the compiler, linker and build tool together. For Rust: rustc, a linker and cargo.
- **Target triple** — the name for "which CPU, which OS, which libc" a binary is built for. Ours is `x86_64-alpine-linux-musl`, Alpine's own name for x86-64 Linux with musl and the only one its rustc carries. Upstream's `x86_64-unknown-linux-musl` would need rustup, which the as-shipped rule rules out.
- **crt-static** — the Rust flag that links the C library (musl) into the binary instead of loading it at start. On, the result is a "static-pie": a self-contained binary that can still be loaded at a random address.
- **Crate** — a Rust package. cargo downloads crates, builds them and links them into your binary.
- **FFI and bindings** — FFI (foreign function interface) is how Rust calls code written in C or Zig. A binding crate wraps such a library so it feels like Rust, but the C code still has to be built and linked.
- **"Pure Rust"** — a crate with no C underneath: it builds with cargo alone and links statically without surprises.
- **Memory safety** — the compiler prevents whole classes of bugs (use-after-free, buffer overflows) that cause most crashes and security holes in C. It matters more when an agent writes the code.
- **Lock file** — `Cargo.lock`, the exact version of every crate a build used. `cargo build --locked` refuses to use any other, so what is built is what was tested.
- **Edition** — the dialect of Rust a crate is written in (2021, 2024). Newer compilers build older editions.

## Terminals

- **Sub-agent** — another agent the main one delegates to. Here, usually another balaur process with its own task and a fresh context; Claude Code or Codex only if balaur has installed them.
- **Inbox (mail between balaurs)** — a file that holds the messages for one balaur, one on each line. Another balaur adds a line with the `tell` tool; the receiver's hooks hand the new lines to its model with its next tool result. Nothing is typed into a terminal, so a message can never answer a question meant for the person.
- **PTY and holder** — a PTY is the kernel's fake terminal a program runs in; a holder is a tiny process that keeps it open, so terminals survive a balaur restart.
- **tmux** — a terminal multiplexer: a small server that owns terminals (PTYs) and keeps the programs in them running whether or not anyone is looking. Short commands talk to the server: start a session, type keys into it, print its screen. You can attach to a session to watch or type, and detach again (Ctrl+B, then D) without stopping it.
- **Subprocess vs PTY** — a subprocess runs one command and ends, so its output and exit code are exact. A PTY keeps an interactive program running (a shell, an editor, another agent); knowing when a command inside it has finished takes guesswork, which is why balaur's `sh` tool uses subprocesses.

## The graphical session

- **Wayland and the compositor** — Wayland is the protocol between programs that draw windows and the one program that owns the screen, the compositor. The compositor puts the windows together into one picture and hands each key and mouse move to the right window. There is no separate display server, as there is with X11.
- **sway** — a small tiling Wayland compositor: windows are laid out side by side, not piled up. It reads one plain-text config file, and `swaymsg` asks it questions (the windows, the inputs, as JSON) and gives it commands, which is how the agent drives it.
- **foot** — a small Wayland terminal emulator. balaur's chat runs in it on a machine with a screen, exactly as it runs on the console: both show the same tmux session.
- **libudev and libudev-zero** — libudev is the library programs use to list devices and their kinds ("this is a keyboard"). Its usual version reads what the udev daemon wrote down; libudev-zero works the same out from `/sys` itself, so libinput finds the keyboard and the mouse with no daemon.
- **XDG_RUNTIME_DIR** — a folder that belongs to one user and holds the sockets of their session (sway's, Wayland's). A login manager usually makes it; Balaur OS has none, so the session makes `/tmp/<uid>-runtime-dir`.
- **Firefox profile** — the folder where Firefox keeps cookies, logins and settings. The session gives Firefox one of its own and deletes it when sway ends.

## For the roadmap: what a terminal emulator does

- **Two jobs, two parts** — the emulator decides what should be on screen; the renderer decides how to draw it. alacritty_terminal, like libghostty-vt, is only the first part, which is why balaur and screen can both use the same one.
- **Parser** — reads the byte stream from a program and separates plain text from escape sequences. The rules descend from the 1970s VT100 terminal and xterm.
- **Grid of cells** — the screen model: rows of cells, each holding a character, colours and attributes (bold, underline).
- **Primary and alternate screen** — full-screen apps like vim or agent TUIs switch to a separate alternate screen, and the shell's text returns when they quit.
- **Unicode width** — most characters fill one cell, CJK characters and most emoji fill two, and combining accents fill none. Getting this wrong is the commonest terminal bug.
- **Sixel** — an old DEC format for pixels, encoded as text with a limited palette.
- **Kitty graphics protocol** — the modern way to show images: full-colour PNG or raw pixels sent in chunks, placed at cells, layered above or below text. Terminal browsers and image viewers use it.
- **Kitty keyboard protocol** — reports keys without ambiguity (Ctrl+I and Tab are the same byte in the old scheme). Modern TUIs ask for it.

## For the roadmap: how pixels and keys reach programs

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
- **Seat and seatd** — a seat is one physical set of screen, keyboard and mouse. seatd hands a normal user access to it, so neither sway nor screen needs to run as root. On Balaur OS it hands it to members of the group `seat`.
- **VT (virtual terminal)** — the kernel's text consoles behind Ctrl+Alt+F1…F6. The rescue getty lives on one of them.
- **SysRq** — key combinations the kernel itself answers, whatever programs are doing: Alt+SysRq+R takes the keyboard out of raw mode, Alt+SysRq+K kills every program on the current console. Alpine's kernel enables them.

## For the roadmap: from a character to pixels

- **Font file (TTF, OTF)** — a set of glyph outlines (curves) plus tables describing how to use them.
- **Glyph** — the drawn shape. One character can become one glyph, several, or share one with its neighbours.
- **Shaping** — turning a run of characters into positioned glyphs: ligatures such as `->` becoming an arrow, Arabic letters joining, emoji sequences combining into one picture. HarfBuzz and harfrust do this.
- **Rasterizing** — turning a glyph's curves into pixels at a given size. FreeType and swash do this.
- **Anti-aliasing and hinting** — anti-aliasing softens edges with partial pixels; hinting nudges outlines onto the pixel grid so small text stays sharp.
- **Glyph cache (atlas)** — rasterize each glyph once and reuse the pixels; a terminal draws the same few hundred glyphs over and over.
- **Fallback fonts** — when the main font lacks a character (an emoji, a Nerd Font icon), the next font in the list supplies it.
- **Damage tracking** — redraw only the cells that changed since the last frame; the main reason CPU rendering is fast enough.
- **Alpha blending** — mixing an image with transparency over what's beneath it, used to place kitty-graphics images over the text grid.
