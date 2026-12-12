# Balaur OS — roadmap

What is planned and **not built**. Nothing in this file exists on the device today;
[PLAN.md](PLAN.md) holds what does. Each part says what would start it: under the Pareto
rule, a part is built when something real fails without it, not before. The terms are in
[LEARN.md](LEARN.md).

| Part | Status | What would start it |
| --- | --- | --- |
| A supervised service for the head balaur (below) | Only if needed | balaur crashes in use and nobody notices: today nothing restarts it but the next `balaur` |
| Scheduled runs of balaur (below) | Only if needed | The person asks for a first scheduled task |
| The graphical session: what was built is in PLAN.md; the trials left are below | Built, partly tried | A whole login, a passkey, hotplug, a fresh install with a reboot, and the PC: each one tried, or failing in use |
| `screen`, our own terminal (5 pieces: display, keyboard, emulator, text, images) | Postponed | A named program the person needs, and the exact thing that fails when it runs on the kernel console. Written here as a failing test before any code |
| `term` tools as an extension | Only if needed | Transcripts that show the agent misusing plain `tmux` commands |
| A console font with the Romanian letters (`font-terminus`, `setfont` at boot) | Planned | The person reads Romanian on the console: the kernel's own font drops the marks of `ă ș ț` (SOURCES.md). Check first which Terminus font has the comma-below `ș ț` *(unverified)* |
| An interface that appears after boot (a phone's USB tethering turned on later) brought up by itself, with no `doas ifup usb0` | Only if needed | The person types that line often. ifupdown-ng brings up interfaces at boot only; hotplug means a line in `/etc/mdev.conf`, a file a package owns, or a DHCP daemon such as dhcpcd that watches for new interfaces *(unverified)* |
| A read-only level: every `sh` command under bubblewrap with `/` mounted read-only | Later | The person wants balaur to look without changing anything, for real; a level the gate alone enforces would only be advice. Check first that Alpine's kernel lets a normal user do it *(unverified)* |
| A status line drawn by balaur itself (a scroll region, as APT's progress bar does) | Only if needed | The person wants the `hints` row where tmux is not running, such as in an SSH login. It is a core change to `show`, and the region must be set again after each resize and each full-screen program |
| A headless mode: balaur's events as JSON lines on stdout and prompts on stdin, for a front end that is its own program | Later | A real second front end (`screen`, or another program that drives balaur). The renderer's events (PLAN.md) are the start of its vocabulary. Open: how the question stays the core's when another program owns the terminal *(unverified)* |
| Named values from extensions in the tmux status rows, placed and coloured by one settings file | Only if needed | A third extension that wants room in a status row. Two share the rows today, each with its own options: `hints` has the second row and the right of the first (`@balaur_busy`, `@balaur_asking`, `@balaur_model`, `@balaur_ctx`), `mail` the left of the first (`@balaur_mail`, `@balaur_parent`) |
| A line editor at balaur's prompt: earlier prompts with the up arrow, a message of several lines, lists picked with the arrow keys | Only if needed | The person misses one of them in use. The prompt is the terminal's own line input today, and `/resume` and `/model` take a number. It means the core reads keys one by one and moves the cursor on its input line |
| The model chosen with `/model` kept after balaur is quit, or with the conversation it was chosen in | Only if needed | The person changes to the same model after every start. Today the provider files decide at the start; `echo NAME > ~/.config/balaur/provider` makes one the default |
| A seed for hands-off VM installs (tiny-cloud `cidata`) | Later | Installing the VM often enough to mind the typing |

## The standing head: what was left out

**Decision:** the head balaur starts at boot and stays until the person stops it; that
part is built and is in PLAN.md. This section keeps what was weighed with the person on
Dec 11, 2026 and left out, so that it is not proposed again without a new reason.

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

Since Dec 12, 2026 a well-tested terminal under a small Wayland compositor (`foot` under
sway, both packaged by Alpine) is in the base on a machine with a screen (PLAN.md, "The
graphical session"). It gives almost everything below with no custom code, so `screen`
would now serve only the kernel console: a machine without a GPU path for sway, or a
person who keeps the console (`gui-off`). Until one of those needs more than it has, the
console keeps a console font (`font-terminus`) and `setup-keymap`.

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

Sub-agents are built and tried (PLAN.md, the `sub-agents` skill), and so is mail between
a parent and its children (the `mail` extension). How a parent that waits at its prompt
hears from a child was put to the person on Dec 11, 2026:

| Option | For | Against | Verdict |
| --- | --- | --- | --- |
| Mail waits: the parent gets it with its next tool result or the person's next message, and a row counts it | An extension alone. A parent that wants to hear at once stays in its turn and waits on a tmux channel | A parent at its prompt never speaks up by itself | **Chosen**, and built |
| The core's prompt also listens to the inbox, and mail starts a turn | The parent acts on a child's end while the person does something else or is away | A core change. Turns start with nobody watching, behind the gate alone, and two balaurs can wake each other without end, so it needs a cap | Only if needed: mail sat unread while the person needed the parent to act on it |
| The child types into the parent's prompt (`tmux send-keys`) | An extension alone, and the parent wakes at once | The text counts as the person's: it mixes with a line they are typing, lands in a `$` program, and can answer a question | No |

If plain `tmux` commands prove error-prone in transcripts, wrap the five that matter in
an extension's tools. Tool names may hold only letters, digits, `_` and `-`, so
`term_open`, not `term.open`.

## The graphical session: the options weighed, and what is left (built)

**Decision:** built, and described in PLAN.md ("The graphical session") and
`extensions/gui/README.md`. The person chose it on Dec 12, 2026, over a session started
only on request, after a login from the terminal alone proved too hard. This section keeps
what each choice was weighed against and the trials that are left. What was tried is in
SOURCES.md.

Two changes from the plan as first written: sway's config is the extension's
`sway.conf` (passed with `-c`), not a file in `/etc/sway/config.d`, so taking the folder
out takes all of it away; and the key that opens balaur's window again is Super+Shift+Enter,
since Super+B is sway's own (split).

| Option | For | Against | Verdict |
| --- | --- | --- | --- |
| sway starts at the login on tty1, balaur in a window (`foot -e balaur`) | The person sees one thing, windows when they need them. No getty or service is touched; a failure falls back to the console | The console stops being the first sight of balaur, and a sway that starts but draws badly is a worse failure than one that does not start | **Chosen** by the person |
| sway only when asked (a `gui start`, and back to the chat when it quits) | The console and the boot are untouched | A step before every login that needs a browser | Offered; the person chose the other |
| sway, with libudev-zero | In Alpine's `community`. `swaymsg` gives windows and inputs as JSON, so the agent can drive it from a command line. One library swap, no daemon | Several MiB more than cage. libudev-zero is small and young next to eudev | **Chosen** |
| cage | 54 KiB, one app fullscreen | No way for the agent to ask what is on the screen; one app at a time | A smaller fallback: `session` holds the compositor as one line |
| labwc | 467 KiB, floating windows | Its README says it cannot be controlled with D-Bus, i3 or custom IPC | No |
| dwl | One C file, built on wlroots | Only in edge `testing`; configured by recompiling; no control interface | No |
| eudev with udevd (`setup-devd udev`) | Alpine's documented way | Replaces mdev with a daemon (rule 7) and may leave a boot without devices | Only if libudev-zero fails in use |
| Xorg with static evdev sections | Easy for an agent to drive (xdotool) | Old recipe, root or a seat provider, many security fixes in 2026 | No |
| cog and WPE, Chromium on DRM, Qt eglfs | No compositor | Not in Alpine 3.25, or unproven on this display | No |
| Device-code logins | No new package; the person types the code on their phone | Few scopes on some services, blocked by some employers; no cookie, CAPTCHA or passkey sites | First, as the `logins` skill; the session is for what it cannot do |
| A Firefox that is given a new address while it runs | One window, its pages kept | Without D-Bus Firefox cannot be reached: a second start shows "Firefox is already running" | No: `browse` closes it and opens it again; the logins stay in the profile |
| Firefox's profile kept across sessions | Logins survive a reboot | Cookies of every site on disk, for the agent to read | No: deleted when sway ends |

Open, each to be settled by a trial:

- [ ] A whole login with a password, two-factor code and CAPTCHA, typed by the person
- [ ] A passkey (WebAuthn) from the VM
- [ ] Hotplug: a keyboard plugged in after sway started (libudev-zero wants uevents on netlink group 0x4, which `mdevd -O 0x4` sends and BusyBox mdev does not *(unverified)*)
- [ ] A fresh install with the new installer step, a reboot, and the login on tty1 itself (the trial ran `session` from tmux, not from `/etc/profile.d/balaur.sh`)
- [ ] The same on the PC with the RTX 5060 Ti (simpledrm, CPU drawing only)
- [ ] A device code for a real service, through the `logins` skill

## Hardware notes

- Wi-Fi's regulatory domain set to Romania: `wireless-regdb` reaches the disk with setup-disk on a machine with Wi-Fi, but no country is set *(unverified)*.
- USB tethering drivers (`cdc_ether`, `cdc_ncm`, `rndis_host`): no firmware needed, the day-one way online when Wi-Fi isn't working yet.
- **NVIDIA RTX 5060 Ti (Blackwell):** runs on simpledrm, the kernel's generic driver that reuses the framebuffer UEFI already set up. That is all screen needs: a picture it can draw into with the CPU. We do not build NVIDIA's open kernel modules (Alpine doesn't package them for its kernel, so it would break the base rule), and NVIDIA's GL, Vulkan and CUDA userspace is closed and glibc-only anyway. Limits of simpledrm: the resolution is whatever the firmware picked, there is no mode switching or refresh-rate control, only the output the firmware lit up works, and there is no GPU acceleration. Nouveau, which ships in Alpine's kernel, may gain Blackwell display support with `linux-firmware-nvidia` *(unverified)*; if it does, it is allowed under the base rule and can be tried. If nouveau loads and breaks the picture, keep it from loading with a modprobe blacklist entry. The development VM uses the same mechanism: `blacklist bochs` in `/etc/modprobe.d/` stops QEMU's own display driver from replacing simpledrm, so screen is developed on the driver the real PC uses. It works because mdev loads drivers with `modprobe -b`, which honours blacklists.
