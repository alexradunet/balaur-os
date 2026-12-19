# Alternatives to kmscon with inline pixel graphics (sixel / kitty graphics)

Local checks were made on this machine (Fedora 45, kernel 7.3.9) on 2026-12-17 with `dnf info` and `dnf repoquery`, using read-only commands. They are marked "[local]" below.

## 1. cage + foot as a kmscon replacement on the login console

### Takeaway
cage 0.3.1 and foot 1.28.0 are both in the Fedora repos, and cage is already installed. foot has had stable sixel support since 1.2.0 and ships a catppuccin-mocha theme. It does not implement the kitty graphics protocol. Running `cage -- foot` from tty1 autologin is a working, small stack. It is still a Wayland compositor plus a GPU client in place of a single KMS program, and nobody has published a tested recipe for this exact setup as a general console.

### Cited Findings
- [local] Fedora 45 repos: `foot 1.28.0` (not installed), `cage 0.3.1` (already installed, with `wlroots 0.20.2`), `greetd 0.10.3`, `tuigreet` available, `kmscon 10.1.3` installed.
- [local] foot's runtime dependencies are small: fcft, fontconfig, pixman, utf8proc, wayland-client/cursor and xkbcommon. It needs no GL and no Python.
- [local] Fedora's foot package ships `/usr/share/foot/themes/catppuccin-mocha` (also frappe, latte and macchiato), so the theme comes with the package.
- foot lists "Sixel image support" as a feature and has a server (daemon) mode — [foot README](https://codeberg.org/dnkl/foot)
- Sixel support arrived in foot 1.2.0 ("Sixel graphics support"). Since 1.12.0 it can be turned off with `[tweak].sixel=no`. The 1.20–1.28 changelogs contain no sixel or graphics regressions. The only kitty-related items are the kitty text-sizing protocol (OSC 66, 1.21.0) and a crash fix for it in 1.28.0 — [foot CHANGELOG](https://codeberg.org/dnkl/foot/raw/branch/master/CHANGELOG.md)
- foot does **not** support the kitty graphics protocol: "Sixel: yes – ReGIS: no – iTerm2: no – Kitty: no" (ucs-detect results for foot 1.27.0) — [ucs-detect foot results](https://ucs-detect.readthedocs.io/sw_results/foot.html)
- cage options: `-m last|extend` sets multi-monitor behaviour (`last` uses only the last connected monitor, `extend` spans all monitors). `-s` allows VT switching, which implies it is **off by default**. `-d` asks clients not to draw decorations. Keyboard layout comes from the `XKB_DEFAULT_*` environment variables — [cage(1) man page](https://raw.githubusercontent.com/cage-kiosk/cage/master/cage.1.scd)
- cage is "a Wayland kiosk" that "runs a single, maximized application". On a TTY it uses the KMS/DRM backend. It builds against wlroots 0.20 — [cage README](https://github.com/cage-kiosk/cage)
- The cage wiki's boot recipe is a `cage@.service` template unit. It conflicts with getty on the same TTY, runs as a set user with `PAMName=cage` and `Restart=always`, and needs a small PAM file (`pam_unix` + `pam_systemd`) plus `graphical.target`. wlroots must be built with logind support — [cage wiki: Starting Cage on boot with systemd](https://github.com/cage-kiosk/cage/wiki/Starting-Cage-on-boot-with-systemd)
- One Arch forum user found that cage did not show up on the requested TTY and that restarting the service hung. The thread is marked solved, but I did not see the fix — [bbs.archlinux.org](https://bbs.archlinux.org/viewtopic.php?id=302160) (cited from the search summary; I did not read the full thread)
- The simpler option is a getty autologin drop-in (`getty@tty1.service.d/autologin.conf` with `agetty --autologin`) and launching from the shell profile — [ArchWiki: Getty](https://wiki.archlinux.org/title/Getty)
- The closest published example is a "cage + foot kiosk" on a Raspberry Pi, started by tty1 console autologin. Its motivation was 24-bit colour, because the kernel console has 16. The PR says mouse support is not included and was tested with a fake cage, so it was not verified end to end — [distrodaw PR #5](https://github.com/jaimevillegas/distrodaw/pull/5)

### Inferences
- The lowest-part recipe is getty autologin on tty1, then `[ "$(tty)" = /dev/tty1 ] && exec cage -s -- foot -e tmux new -A -s main` in `~/.bash_profile`. That needs no extra daemon, no PAM file and no greeter. `-s` keeps Ctrl+Alt+Fn usable. Other TTYs can keep kmscon or getty for rescue.
- Boot messages before login still appear on the kernel console or kmscon. cage only takes over after login.
- On multi-monitor setups cage gives one surface (`last`) or one stretched surface (`extend`). It cannot mirror monitors or run per-monitor terminals the way kmscon handles each display. For a single laptop or desktop monitor this does not matter.
- foot + sixel covers the "images in the terminal" goal. Sixel video (for example `mpv --vo=sixel`) works but is CPU-heavy. tmux passes sixel through in tmux 3.4 and later when built with sixel support. [local] tmux here is 3.8 and its binary contains "sixel" strings, so it is likely built with sixel. This was not verified at runtime.
- Compared with kmscon, the setup adds cage, wlroots and foot, but all three are in Fedora and foot is a small, focused tool. That fits the AGENTS.md principles. Font configuration moves to `foot.ini` (fontconfig names), and the palette comes from the shipped catppuccin-mocha theme. foot also gains things kmscon lacks: OSC 52 clipboard (within the Wayland session), ligature-free but good fcft rendering, and colour emoji.

### Gaps
- No source tests resource use (RAM, idle CPU or power) of cage+foot against kmscon.
- How cage + `-s` VT switching behaves under logind with Ctrl+Alt+Fn on Fedora 45 is untested in any source I found. It needs a hands-on test.
- I found no source for how cage handles monitor hotplug while running a terminal.

## 2. kitty / ghostty / wezterm under cage

### Takeaway
Of the three, only kitty is in the Fedora repos (0.48.2). It supports the kitty graphics protocol, but it pulls in Python and X11 libraries and needs GPU rendering. ghostty and wezterm are Copr-only, which breaks the "Fedora packages" rule. kitty is the only Fedora-packaged way to get the kitty graphics protocol, and it is much heavier than foot.

### Cited Findings
- [local] `kitty 0.48.2` is in the Fedora repo. It requires `libpython3.15`, `libX11`, `libX11-xcb`, `libXcursor`, `libxkbcommon-x11`, cairo, harfbuzz, lcms2, dbus and OpenSSL, plus `kitty-kitten`, `kitty-shell-integration` and `kitty-terminfo` subpackages.
- [local] `ghostty`, `wezterm`, `contour`, `mlterm`, `yaft` and `fbpad` all returned no package in the Fedora 45 repos.
- kitty "caches alpha masks of each rendered character on the GPU", and the FAQ says it "does not require a powerful GPU" — [kitty FAQ](https://sw.kovidgoyal.net/kitty/faq/)
- kitty defines and implements the kitty terminal graphics protocol — [kitty graphics protocol](https://sw.kovidgoyal.net/kitty/graphics-protocol/)
- ghostty is available only from community Coprs (scottames/ghostty is the one upstream docs point to). There is a Fedora review request (bug 2334903), but I found no evidence it reached the official repos — [Copr scottames/ghostty](https://copr.fedorainfracloud.org/coprs/scottames/ghostty); [RHBZ 2334903](https://bugzilla.redhat.com/show_bug.cgi?id=2334903)
- wezterm's official Fedora build is a nightly Copr from its author — [Copr wezfurlong/wezterm-nightly](https://copr.fedorainfracloud.org/coprs/wezfurlong/wezterm-nightly)

### Inferences
- kitty under cage works the same way as foot (`cage -s -- kitty`). It costs Python, X11 client libraries and a GL stack. The GL stack is already present because cage/wlroots uses it. It is only worth it if a specific tool needs the kitty protocol rather than sixel.
- ghostty and wezterm would add a third-party repo, so they are out under the project's principles.

### Gaps
- I did not find kitty's exact minimum OpenGL version in the fetched pages. From memory it is OpenGL 3.3, but that is not verified. I also did not find whether kitty runs acceptably on llvmpipe.
- I did not check sixel support for kitty, ghostty or wezterm with a source (kitty is generally said not to support sixel; unverified here).

## 3. Pure DRM/fbdev terminals with sixel (yaft, yaft-drm, mlterm-fb, fbterm, fbpad)

### Takeaway
None of these is in the Fedora repos except fbterm, and fbterm has no sixel. This machine has **no `/dev/fb*`** (DRM only), so legacy fbdev terminals (yaft, mlterm-fb, fbterm, fbpad) cannot run on it. The only live option is the **yaft-drm** fork: sixel on DRM dumb buffers, from a personal Copr. It is interesting but young, single-maintainer and outside Fedora.

### Cited Findings
- [local] `ls /dev/fb*` finds nothing. Only `/dev/dri/card1` and `renderD128` exist. `fbterm 1.7` is in the Fedora repo, while yaft, fbpad and mlterm are not.
- Upstream yaft lists sixel as "experimental". The README's last-update note is from 2018. A chafa maintainer said it "doesn't appear to be maintained anymore" — [yaft GitHub](https://github.com/uobikiemukot/yaft); [chafa issue #200](https://www.github.com/hpjansson/chafa/issues/200)
- yaft-drm is a fork that replaces `/dev/fb0` with DRM dumb buffers, "because modern platforms such as Fedora 43 and RHEL 10 are removing the fbdev device". Its features are sixel, evdev mouse with xterm SGR mouse reporting for tmux, Nerd Font and powerline glyphs, and `-c "tmux new -s Console"` kiosk launch. It is packaged in Copr `greg-at-redhat/brow6el` for Fedora 43 and RHEL 10. Use as a login shell needs the `video` and `input` groups. It is validated only on iDRAC, Pi-KVM, JetKVM and QEMU. The docs were built 2026-05-01, and there is no stated version. Truecolor and the kitty protocol are not mentioned — [yaft-drm site](https://gprocunier.github.io/yaft-drm/)
- mlterm has a framebuffer frontend (`--with-gui=fb`, which produces `mlterm-fb`) with sixel. The sources found are mostly NetBSD-oriented and older — [NetBSD tech-x11](https://mail-index.netbsd.org/tech-x11/2022/07/07/msg002307.html); [Debian mlterm console source](https://sources.debian.org/src/mlterm/3.9.4-3/uitoolkit/console/ui_display.c)

### Inferences
- On this hardware mlterm-fb and upstream yaft are effectively dead ends: they need fbdev, which is absent, and Fedora does not package them.
- yaft-drm is the only "pure console with sixel" candidate. It has fewer moving parts than cage+foot (one program), but it is a Copr from one person, has a narrow validation list, and its font rendering and truecolor are unknown. It does not meet the "stable, packaged in Fedora" bar today.

### Gaps
- I did not verify whether Fedora builds mlterm at all. The repoquery found none, and I did not look for a Copr. I also did not check whether mlterm-fb has a DRM backend.
- I found no maintenance metrics for yaft-drm (commit dates, issue activity).

## 4. Does kmscon itself (or a fork) support sixel or graphics?

### Takeaway
No. kmscon has an open-ended sixel feature request (#138, from 2020) and no implementation. Its official answer for graphics or video is `kmscon-launch-gui`, which backgrounds kmscon and runs a separate Wayland compositor such as cage full-screen. That is probably the "video" item the user saw in the README.

### Cited Findings
- kmscon README: graphical apps can't run alongside it because kmscon owns the GPU. `kmscon-launch-gui` "put kmscon in the background, and is able to start a gui application", for example `kmscon-launch-gui cage -- mpv test.mp4`. mpv needs a compositor like cage, "or the keyboard input won't work". The script "won't work to launch another GUI that uses libseat". The project returned from Aetf's fork to kmscon/kmscon in 2025 — [kmscon README](https://github.com/kmscon/kmscon)
- Issue #138 "Feature: Sixel support" was opened on 2020-11-29 and has 14 comments — [kmscon issues search](https://github.com/kmscon/kmscon/issues?q=sixel); [#138](https://github.com/kmscon/kmscon/issues/138)
- [local] The installed `/usr/bin/kmscon-launch-gui` sends the private escape `OSC setBackground`. It wraps that in a tmux DCS passthrough when `TERM_PROGRAM=tmux`. It then sleeps 0.2 s so kmscon can drop DRM master, runs the command, and waits for the user to switch back to the original VT. Finally it sends `OSC setForeground`.
- [local] The kmscon 10.1.3 binary and its modules contain no "sixel" string.

### Inferences
- No kmscon fork with sixel turned up in searches.

### Gaps
- I did not read the comments on #138, so I don't know whether a maintainer is open to sixel or whether a branch exists.

## 5. Hybrid: keep kmscon, use kmscon-launch-gui to run `cage -- foot -e tmux attach` when graphics are needed

### Takeaway
This works with the stock tools (kmscon-launch-gui ships in Fedora's kmscon, and cage is already installed). It is the lowest-risk path: kmscon stays the boot and login console, and a single command flips into a sixel-capable foot attached to the same tmux session. foot is the only new package.

### Cited Findings
- `kmscon-launch-gui cage -- <app>` is the documented upstream pattern — [kmscon README](https://github.com/kmscon/kmscon)
- [local] The script already handles running from inside tmux (DCS passthrough), so it can be called from a tmux pane or key binding inside kmscon.
- [local] foot (1.28.0, sixel) is in Fedora with the catppuccin-mocha theme included, and cage 0.3.1 is installed.

### Inferences
- Suggested flow: a tmux key binding runs `kmscon-launch-gui cage -s -- foot -e tmux attach`. kmscon goes to the background, foot shows the **same tmux session** with sixel working, and exiting foot (detach or close) returns to kmscon. Because both clients attach to the same tmux server, tmux will resize to the active client. A plain `cage -- mpv file.mp4` launch also works for real video.
- Over SSH none of the console choices matter. What matters is the *client* terminal's graphics support plus tmux passthrough. foot locally and any sixel/kitty-capable terminal remotely both work if tmux is built with sixel or allows passthrough.
- If the hybrid toggle gets used most of the time, the next step is the full switch (section 1: autologin and `exec cage -s -- foot -e tmux new -A`), keeping kmscon on another VT as a fallback.
- Ranking by the project's principles: (1) the hybrid, which adds one Fedora package and keeps kmscon. (2) cage+foot as the main console, which is still all Fedora packages and adds colour emoji and OSC 52. (3) cage+kitty, only if the kitty protocol is needed. (4) yaft-drm, which is a Copr from one maintainer and not proven. Avoid fbdev terminals (no `/dev/fb0` here) and ghostty/wezterm (Copr only).

### Gaps
- `kmscon-launch-gui` + cage + foot + tmux re-attach has not been tested on this machine (installing is out of scope). Whether foot's sixel output reaches the screen through tmux 3.8 here is unverified.
- The README says libseat-based GUIs fail under kmscon-launch-gui. It was not checked whether Fedora's kmscon runs with libseat (man page: default off), or whether cage/wlroots here uses logind or libseat. Either could break the hybrid and needs a hands-on test.
