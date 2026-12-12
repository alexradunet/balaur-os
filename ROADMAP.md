# Balaur OS — roadmap

What is planned and **not built**. Nothing in this file exists on the device today;
[PLAN.md](PLAN.md) holds what does. Each part says what would start it: under the Pareto
rule, a part is built when something real fails without it, not before. The terms are in
[LEARN.md](LEARN.md).

| Part | Status | What would start it |
| --- | --- | --- |
| A supervised service for the head balaur (below) | Only if needed | balaur crashes in use and nobody notices: today nothing restarts it but the next `balaur` |
| Scheduled runs of balaur (below) | Only if needed | The person asks for a first scheduled task |
| A graphical session in the base: sway starts at the person's login on tty1 with balaur in a window; Firefox on request (below) | Planned | Decided with the person on Dec 12, 2026. Tried in the VM (SOURCES.md); the installer step, the login script, the sway settings and the `gui` extension are not written |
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

Two of our own rules decide this, and the cost should be said plainly. "Terminal-only"
rules out a well-tested terminal under a minimal Wayland compositor (`foot` under
`cage`, both packaged by Alpine), which would give almost everything below with no
custom code. That route was tried on Dec 12, 2026, and "A graphical session on demand"
below plans it as an extension. "No udev" is stricter than "Alpine as shipped" requires, since Alpine's own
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

## A graphical session in the base (planned)

**Decision:** sway, `foot`, `seatd`, a font and `libudev-zero` belong to the base, and the
person's login on tty1 starts a sway session with balaur in a window. It was put to the
person on Dec 12, 2026, after a login from the terminal alone proved too hard, and they
chose it over a session started only on request. Firefox, for the logins a console cannot
finish (OAuth, SSO, two-factor, CAPTCHA), stays a package installed on request: it is 265
MiB. Balaur's Rust core does not change: a `gui` extension drives sway through
`swaymsg`. Nothing here is built. What was tried is in SOURCES.md.

```
boot: OpenRC starts seatd and, from /etc/local.d, the head balaur in tmux (as today)
login on tty1 -> /etc/profile.d/balaur.sh
                   |-- sway starts (WLR_RENDERER=pixman: CPU drawing on simpledrm)
                   |     |-- input: libinput -> libudev-zero (reads sysfs, no daemon)
                   |     |-- foot -e balaur   joins the head in tmux (a bare balaur does)
                   |     `-- firefox          on request, DBUS_SESSION_BUS_ADDRESS=disabled:
                   `-- sway fails or ends: plain balaur on the console, as today
agent's hands: swaymsg (windows and inputs as JSON), run from the head or from SSH
rescue: tty2, SSH and root's login stay plain shells; Ctrl+Alt+F2 leaves sway (not tried)
```

Why the login script and not a service. The head already starts at boot and outlives
the person's login (the `head` extension), so the window is only a view: closing it
leaves balaur running, as Ctrl+D does on the console. The getty file stays untouched, a
rule of this project. A sway that fails (a GPU the CPU drawing does not cover) costs one
failed start and then the console, where the person is today. A service that started sway
at boot, before any login, would put a graphical session on a machine nobody has logged in
to, and a failure there would have no console to fall back to.

What the VM trial showed, and what it did not:

| Piece | Result |
| --- | --- |
| seatd as a normal user (group `seat`) | Works; its OpenRC service has to be in the boot runlevel |
| libudev-zero in place of eudev-libs | apk swaps them (`eudev-libs` is purged, nothing else); sway then sees the keyboard and the mouse with no udev daemon and no `/run/udev` |
| sway on simpledrm with `WLR_RENDERER=pixman` | Draws, with its bar; `swaymsg -t get_inputs` and `get_tree` answer in JSON |
| Typing | A key sent through QEMU reached foot |
| Firefox 161, no D-Bus daemon | Draws GitHub's sign-in page, with its Google, Apple and passkey buttons; about 900 MB of RAM in use with it open |
| A whole login, a CAPTCHA, a passkey | Not tried |
| A key plugged in after sway started | Not tried (libudev-zero wants uevents on netlink group 0x4, which `mdevd -O 0x4` sends and BusyBox mdev does not) *(unverified)* |
| A real PC with the RTX 5060 Ti, a reboot, a second login | Not tried |

What each choice was weighed against, with what the research found (read, not run, unless
SOURCES.md says so):

| Option | For | Against | Verdict |
| --- | --- | --- | --- |
| sway starts at the login on tty1, balaur in a window (`foot -e balaur`) | The person sees one thing, windows when they need them. No getty or service is touched; a failure falls back to the console | The console stops being the first sight of balaur, and a sway that starts but draws badly is a worse failure than one that does not start | **Chosen** by the person |
| sway only when asked (a `gui start`, and back to the chat when it quits) | The console and the boot are untouched | A step before every login that needs a browser | Offered; the person chose the other |
| sway, with libudev-zero | In Alpine's stable repository. `swaymsg` gives windows and inputs as JSON, so the agent can drive it from a command line. The only change to a package Alpine owns is one library swap, no daemon | Several MiB more than cage. libudev-zero is small and young next to eudev | **Chosen** |
| cage | 54 KiB, one app fullscreen | No way for the agent to ask what is on the screen; one app at a time. Same libinput need | Kept as a smaller fallback; the start script holds the compositor as one line, so swapping it is small |
| labwc | In the stable repository, 467 KiB, floating windows | Its README says it cannot be controlled with D-Bus, i3 or custom IPC, so the agent would have to fake key presses | No |
| dwl | One C file, built on wlroots | Only in edge `testing`; configured by recompiling; no control interface by default | No |
| eudev with udevd (`setup-devd udev`) | Alpine's documented way; works | Replaces mdev with a daemon, breaks rule 7 and may leave a boot without devices | Only if libudev-zero fails in use |
| A script that writes `/run/udev/data/c13:N` for eudev's libudev | No daemon | About 20 lines of shell that classify devices, to test and keep | Fallback if libudev-zero fails |
| Xorg with static evdev sections | Easy for an agent to drive (xdotool) | Old recipe, root or a seat provider, many security fixes in 2026 | No |
| cog and WPE, Chromium on the DRM platform, Qt eglfs | No compositor | cog and wpewebkit are not in Alpine 3.25 or edge; cog needs libudev and libinput too; the rest are unproven on this display | No |
| Device-code logins (GitHub, AWS, Cloudflare, Tailscale, Microsoft) and token prompts | No new package; the person types the code on their phone | Google's flow covers few scopes, work tenants may block Microsoft's, and cookie, CAPTCHA and two-factor sites cannot use it | Try first, as a skill alone; the session is for what it cannot do |
| Headless Chromium reached through an SSH tunnel from the person's own browser | No compositor, one package | Screen input is unverified; no phone | Not tried; a later option |
| Another distribution | Packages that assume udev | Every part of this project rests on Alpine as shipped, and the others run udev too | No |

What would be built, in the order of trying it:

1. A skill that says which logins a device code covers and prints the code and the address, with no new package. It can ship first.
2. A start and a stop script for the session, in `extensions/gui/` and in `extensions.off/` until tried. The start script sets `XDG_RUNTIME_DIR` and `LIBSEAT_BACKEND=seatd`. The session has to be started from a login made after the `seat` group was added: a tmux server started before that has the old groups, and seatd refuses it.
3. In `install/install.sh`, from `community` (a repository the installed system keeps commented out; the first trial passed it on the command line): `apk add sway libudev-zero seatd foot font-dejavu`, `rc-update add seatd default`, and `addgroup <user> seat`. Sway reads `/etc/sway/config.d/*`, which is where a file named `balaur` goes (rule 8): its `exec foot -e balaur`, and nothing else; the person's own `~/.config/sway/config` wins for anything they set.
4. In `/etc/profile.d/balaur.sh`, on tty1 only: start sway, and run `balaur` on the console if sway ends within a few seconds or exits with an error. `install/check` gets a case for each branch, with a stand-in sway.
5. A `gui` tool for the model, once the scripts are tried: `swaymsg` for the tree and the inputs, `exec` for programs, Firefox with its own profile that the stop script deletes.

Rules this touches. Rule 5 ("terminal-only") ends: the base gains a Wayland compositor, and
the criterion "Terminal-only" in PLAN.md and AGENTS.md has to be rewritten, with the
person's yes on the wording, when the installer step is built. What stays terminal-only
is the way in: the getties, tty2, SSH and root's login. Rule 7 holds: no D-Bus, systemd or
udev daemon runs (`dbus-libs`, `libelogind` and `pipewire-libs` arrive as libraries, and
`basu` with sway). Rule 8 is stretched once: libudev-zero replaces the package
`eudev-libs`, which apk does by itself, on every install. Rule 9
holds: the core names nothing, and the sway and Firefox commands live in the extension.
PLAN.md and AGENTS.md change when the installer step is built and tried, not before;
PLAN.md is at its size limit, so a section of it must shrink first. The installed size
grows by the packages above (about 50, mostly Mesa, wlroots and fonts) on every install.

Open, each to be settled by a trial in the VM:

- [ ] A whole login with a password, two-factor code and CAPTCHA, typed by the person
- [ ] A passkey (WebAuthn) from the VM
- [ ] Hotplug: a keyboard plugged in after sway started, with `mdevd -O 0x4` or libudev-zero's helper
- [ ] A reboot with seatd in the boot runlevel, and the installer adding the `seat` group
- [ ] The same on the PC with the RTX 5060 Ti (simpledrm, CPU drawing only)
- [ ] The login script on tty1: sway starts from it, `foot -e balaur` joins the head, and a sway that fails or ends falls back to `balaur` on the console
- [ ] Ctrl+Alt+F2 from inside sway reaches the rescue login on tty2, and back
- [ ] Closing the foot window leaves the head running, and the next login joins it
- [ ] The `hints` and `mail` status rows still draw inside foot (they are tmux's, so they should)

## Hardware notes

- Wi-Fi's regulatory domain set to Romania: `wireless-regdb` reaches the disk with setup-disk on a machine with Wi-Fi, but no country is set *(unverified)*.
- USB tethering drivers (`cdc_ether`, `cdc_ncm`, `rndis_host`): no firmware needed, the day-one way online when Wi-Fi isn't working yet.
- **NVIDIA RTX 5060 Ti (Blackwell):** runs on simpledrm, the kernel's generic driver that reuses the framebuffer UEFI already set up. That is all screen needs: a picture it can draw into with the CPU. We do not build NVIDIA's open kernel modules (Alpine doesn't package them for its kernel, so it would break the base rule), and NVIDIA's GL, Vulkan and CUDA userspace is closed and glibc-only anyway. Limits of simpledrm: the resolution is whatever the firmware picked, there is no mode switching or refresh-rate control, only the output the firmware lit up works, and there is no GPU acceleration. Nouveau, which ships in Alpine's kernel, may gain Blackwell display support with `linux-firmware-nvidia` *(unverified)*; if it does, it is allowed under the base rule and can be tried. If nouveau loads and breaks the picture, keep it from loading with a modprobe blacklist entry. The development VM uses the same mechanism: `blacklist bochs` in `/etc/modprobe.d/` stops QEMU's own display driver from replacing simpledrm, so screen is developed on the driver the real PC uses. It works because mdev loads drivers with `modprobe -b`, which honours blacklists.
