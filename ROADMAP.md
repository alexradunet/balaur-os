# Balaur OS — roadmap

What is planned and **not built**. Nothing in this file exists on the device today;
[PLAN.md](PLAN.md) holds what does. Each part says what would start it: under the Pareto
rule, a part is built when something real fails without it, not before. The terms are in
[LEARN.md](LEARN.md).

| Part | Status | What would start it |
| --- | --- | --- |
| The standing head: balaur starts at boot and stays until the person stops it (6 pieces, below) | Planned, being built | The person's decision of Dec 11, 2026: balaur is a part of the system, not a program the login opens |
| `screen`, our own terminal (5 pieces: display, keyboard, emulator, text, images) | Postponed | A named program the person needs, and the exact thing that fails when it runs on the kernel console. Written here as a failing test before any code |
| `term` tools as an extension | Only if needed | Transcripts that show the agent misusing plain `tmux` commands |
| A console font with the Romanian letters (`font-terminus`, `setfont` at boot) | Planned | The person reads Romanian on the console: the kernel's own font drops the marks of `ă ș ț` (SOURCES.md). Check first which Terminus font has the comma-below `ș ț` *(unverified)* |
| Wi-Fi setup (wpa_supplicant, wireless-regdb, firmware) | Planned | The first machine without a wired port; USB tethering covers the install today |
| A read-only level: every `sh` command under bubblewrap with `/` mounted read-only | Later | The person wants balaur to look without changing anything, for real; a level the gate alone enforces would only be advice. Check first that Alpine's kernel lets a normal user do it *(unverified)* |
| A status line drawn by balaur itself (a scroll region, as APT's progress bar does) | Only if needed | The person wants the `hints` row where tmux is not running, such as in an SSH login. It is a core change to `show`, and the region must be set again after each resize and each full-screen program |
| A headless mode: balaur's events as JSON lines on stdout and prompts on stdin, for a front end that is its own program | Later | A real second front end (`screen`, or another program that drives balaur). The renderer's events (PLAN.md) are the start of its vocabulary. Open: how the question stays the core's when another program owns the terminal *(unverified)* |
| Named values from extensions in the tmux status rows, placed and coloured by one settings file | Only if needed | A second extension that wants room in a status row; `hints` does it for itself today with `@balaur_busy` |
| A seed for hands-off VM installs (tiny-cloud `cidata`) | Later | Installing the VM often enough to mind the typing |

## The standing head (planned)

**Decision:** balaur becomes a standing part of the system and stops being a program the
login opens. One head balaur starts at boot and runs until the person stops it. Logging
in attaches to it, and leaving detaches from it. The login prompt, the getties and tty2
stay as Alpine ships them. Decided with the person on Dec 11, 2026. Nothing below is
built, and no command below was run.

| Piece | How | Where it lives | Status |
| --- | --- | --- | --- |
| Start at boot | `/etc/local.d/balaur.start` starts the tmux session `balaur` as the user `balaur`, and the installer adds OpenRC's `local` service to the default runlevel. Nothing restarts a head that crashed: the next `balaur` typed on any terminal starts it | The installer | Planned |
| Ctrl+D leaves | A tmux key. In the session `balaur`, while balaur itself has the terminal, Ctrl+D detaches, and so logs out, and balaur keeps running. In a `$` shell or a running command it stays Ctrl+D *(unverified: it rests on tmux's `pane_current_command`)* | A shipped extension, `head`, with `tmux.conf` and `tmux.off.conf` | Planned |
| Stopping the head | Ctrl+B then a key that sends the real Ctrl+D to balaur, which quits as it does today. Needed after `balaur --rebuild` | The `head` extension | Planned |
| Leaving ends yolo | A tmux hook (`client-detached`) removes the yolo rule once no terminal is attached to the head *(unverified: that it fires when an SSH connection drops)*. balaur switches yolo off when the rule file is gone | The `head` extension, and a change to the core | Planned; the core change needs the person's yes on its diff |
| `/new` | Typed at the prompt: a fresh conversation, with the old log kept beside the new one, as `--new` does at the start | The core | Planned; needs the person's yes on its diff |
| A `health` skill | The commands to run when the person asks how the machine is (services, disk, upgrades, the boot log), each one tried | `skills/health.md` | Planned |

Without this, yolo would outlive the person's visit: today it ends when balaur quits, and
a head that never quits would keep root without a password while nobody is there.

What was weighed and left out:

| Option | For | Against | Verdict |
| --- | --- | --- | --- |
| Autologin on tty1 | No password at boot | It edits `/etc/inittab`, a file a package owns, and breaks the rule that the getties are never touched. Anyone at the keyboard gets the agent and the home folder. With the head already running at boot, it saves one password | No |
| A supervised OpenRC service (`/etc/init.d/balaur`, `supervise-daemon`) | Listed by `rc-status`; restarted after a crash | The supervisor would watch the tmux server, not balaur inside it *(unverified)* | No, until balaur crashes unseen in use |
| An OpenRC user service | The agent could change it without root | The newest and least tested of the three ways to start it | No |
| An inbox: checks run by cron write events (a crashed service, upgrades) to a folder, a status row marks them, and the model gets them with the next message | The system tells balaur what happened | A folder, a cron job, a hook and a row, for events nobody has missed yet | No: dropped by the person. The `health` skill covers asking |
| `balaur ask` and `balaur tell` from other shells (a piped one-off question, a note for the head) | balaur as a command among commands | A bare `balaur` already joins the head from any terminal | No: dropped by the person |
| Scheduled runs (a crontab line with `--task`) | Work while the person is away | Between an unwatched run and the home folder and the network stands only the permission gate, which matches text. Root stays behind the password | Only if needed: the person asks for a first scheduled task. Decided for that day: it may act inside the home folder, and a question nobody can answer is a no, which the report says |

## Why `screen` waits

v0 is a line-based chat, and the kernel console carries it. What the console lacks
(wide Unicode, a modern keyboard protocol, images) matters for full-screen programs,
which nothing on the device needs yet. Writing a terminal that owns the display and the
keyboard is the largest program this project could take on, and handing those two
between programs is where such projects find their bugs: a userspace console more than
ten years old slipped a release when a large distribution adopted it in 2026
(SOURCES.md). A custom console would also end the stock lessons this OS wants to teach:
once a program owns the display, `setfont` and `loadkeys` no longer apply.

Two of our own rules decide this, and the cost should be said plainly. "Terminal-only"
rules out a well-tested terminal under a minimal Wayland compositor (`foot` under
`cage`, both packaged by Alpine), which would give almost everything below with no
custom code. "No udev" is stricter than "Alpine as shipped" requires, since Alpine's own
`setup-devd` offers udev. While both rules stay, the honest consequence is "the kernel
console for a long time", with a console font (`font-terminus`) and `setup-keymap`.

The name `screen` collides with GNU Screen, which is what every search and every
agent's memory returns for it. Pick another before the first line is written.

If it is ever built, it starts from the person's login and not from boot, so the rescue
login on tty2 stays free by construction, and it needs no supervisor of its own: the
`balaur` command's "build beside, check, keep the previous" is the pattern.

The design below is kept as it was written, as the starting point for that day. None of
it was run.

## Terminal emulation core (planned)

**Decision:** alacritty_terminal for v0, shared by balaur and screen. It is pure Rust, mature and built by cargo alone, so no Zig toolchain is needed on the device. libghostty-vt replaces it the day kitty graphics (images, a browser in a pane) become a real need.

| Option | Language, maturity | Kitty graphics | For | Against | Verdict |
| --- | --- | --- | --- | --- | --- |
| libghostty-vt | Zig with a C API; Rust crate 0.2; extracted from Ghostty | Yes, complete since Ghostty 1.4 | Fuzzed parser from a widely used terminal; no libc dependency; also used by herdr-core | Young as a standalone library: the Rust crate (0.2.2, published from a third-party repo) declares its API unstable with breaking changes expected; building needs Zig. Its kitty graphics support only stores images and placements; screen still draws the pixels | When graphics become a real need |
| libvterm | C; Neovim's terminal library | No *(unverified)* | Small, very stable, easy to build | No images, so no browser or GUI-in-terminal | Fallback if alacritty_terminal falls short |
| libtsm | C; kmscon's state machine | No | Proven on bare consoles | Older feature set | No |
| alacritty_terminal | Rust; mature, the core of Alacritty | No; maintainers declined image protocols | Pure Rust, easy for the agent | Text only, permanently. The kitty keyboard encoding lives in the Alacritty app, not the library, so screen writes it *(unverified)* | **Choose for v0** |
| wezterm-term / termwiz | Rust; from WezTerm | Not in the published crate | Rich feature set | Not cleanly packaged as a library *(unverified)* | No |
| vte crate | Rust; Alacritty's parser only | — | Tiny, well tested | You write the whole screen model yourself | Learning only |
| vt100 crate | Rust; simple screen model | No | Easy to read | Misses many modern sequences | Tests and tools |


## screen: display and input (planned)

**Decision:** drm (drm-rs) with CPU-drawn dumb buffers for output. The keyboard design is evdev plus xkbcommon, with the virtual terminal's keyboard switched off (`K_OFF`), as kmscon does. Reading keymap-translated keys from the VT (`K_XLATE` or `K_UNICODE`) is allowed while screen holds the display, but it delivers no key releases and cannot tell apart many modifier combinations, so it cannot implement the kitty keyboard protocol that modern agent TUIs ask for. It is kept only as a throwaway bootstrap for the first QEMU days; if evdev has to wait, use `K_MEDIUMRAW` instead, which reports press and release for every key, and track modifiers in screen. With the VT keyboard off (or raw), the kernel no longer switches consoles on Ctrl+Alt+Fn *(unverified detail)*, so screen catches those keys itself and calls `VT_ACTIVATE`. If screen hangs, the keyboard is dead to everything else, so two escapes are kept: the supervisor puts the VT back into text mode with a working keyboard (`KD_TEXT`, `K_UNICODE`) whenever screen exits, and SysRq stays enabled as the last way out. Run as root in the VM and under seatd on real hardware. While screen runs as root, every change to it needs a human yes, like a change to balaur; once it runs as the normal user under seatd, the agent may change it alone.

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


## screen: text, rendering and images (planned)

**Decision:** fontdue, a small pure-Rust rasterizer, with no text shaping in v0. A terminal draws one glyph per cell, so shaping (ligatures, complex scripts) is the 20% we skip. Ship known font files and skip fontconfig entirely; FreeType + HarfBuzz stay the fallback if quality falls short.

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


## Sub-agents: what is left (planned)

Sub-agents are built and tried (PLAN.md, the `sub-agents` skill).

If plain `tmux` commands prove error-prone in transcripts, wrap the five that matter in
an extension's tools. Tool names may hold only letters, digits, `_` and `-`, so
`term_open`, not `term.open`.

## Wi-Fi (planned)

wpa_supplicant for the handshake, `wireless-regdb` for the legal channels, firmware for
the chip, all Alpine packages; passwords in `/etc/wpa_supplicant/wpa_supplicant.conf`,
mode 600, never in a repository. iwd is not chosen because it needs D-Bus *(unverified)*.

## Hardware notes

- `wireless-regdb`, so Wi-Fi uses the channels legal in Romania.
- Firmware for the Wi-Fi and Ethernet chips of the machines you own.
- USB tethering drivers (`cdc_ether`, `cdc_ncm`, `rndis_host`): no firmware needed, the day-one way online when Wi-Fi isn't working yet.
- **NVIDIA RTX 5060 Ti (Blackwell):** runs on simpledrm, the kernel's generic driver that reuses the framebuffer UEFI already set up. That is all screen needs: a picture it can draw into with the CPU. We do not build NVIDIA's open kernel modules (Alpine doesn't package them for its kernel, so it would break the base rule), and NVIDIA's GL, Vulkan and CUDA userspace is closed and glibc-only anyway. Limits of simpledrm: the resolution is whatever the firmware picked, there is no mode switching or refresh-rate control, only the output the firmware lit up works, and there is no GPU acceleration. Nouveau, which ships in Alpine's kernel, may gain Blackwell display support with `linux-firmware-nvidia` *(unverified)*; if it does, it is allowed under the base rule and can be tried. If nouveau loads and breaks the picture, keep it from loading with a modprobe blacklist entry. The development VM uses the same mechanism: `blacklist bochs` in `/etc/modprobe.d/` stops QEMU's own display driver from replacing simpledrm, so screen is developed on the driver the real PC uses. It works because mdev loads drivers with `modprobe -b`, which honours blacklists.
