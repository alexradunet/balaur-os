# kmscon / libtsm upstream status for inline pixel graphics (sixel, kitty graphics)

Research date: 2026-12-17. Local machine: Fedora 45, `kmscon-10.1.3-3.fc45`, `kmscon-freetype-10.1.3-3.fc45`, `libtsm-4.8.1-1.fc45`, `tmux-3.8-2.fc45`.

## Upstream status: issues, PRs, roadmap, releases for sixel, kitty graphics, images and "extensions"

### Takeaway
Upstream kmscon has no sixel or kitty graphics support in any release up to v11.0.0-rc.1 (16 Dec 2026). The only tracker item is issue #138, "Feature: Sixel support" (open since 2020). The active contributor (kdj0c) called the work "a huge task that I won't commit to". Upstream's current direction is to move libtsm to Rust (merged in #612, shipped in v11.0.0-rc.1) and later kmscon itself. Graphics are not on that roadmap. Third parties have built working sixel and kitty support in forks: two AI-assisted patches posted to #138, the aaronsb kmscon/libtsm fork, and its Rust successor VTium.

### Cited Findings
- Issue #138 "Feature: Sixel support" was opened 2020-11-29 and is still open. It is the only kmscon issue that matches "sixel", "image", "graphics" or "picture" and is about inline graphics. Searching "kitty" finds only #461 "Kitty Keyboard Protocol", which is about the keyboard, not graphics. — [kmscon#138](https://github.com/kmscon/kmscon/issues/138); [GitHub issue search API, repo:kmscon/kmscon](https://api.github.com/search/issues?q=repo:kmscon/kmscon+sixel)
- kdj0c (Jocelyn Falempe, the main active developer, labelled "Contributor") wrote on 2026-03-14: "Unfortunately libtsm is really not designed for this, it currently only supports a table of cells, so adding Sixel (or the Kitty image protocol, that looks even better), will require rewriting most of libtsm, and a large part of the rendering in kmscon. It's not impossible, it's just a huge task that I won't commit to." — [comment](https://github.com/kmscon/kmscon/issues/138#issuecomment-4060156096)
- trollyjolly wrote on 2026-07-26 that "`tsm-vte` already includes dcs handling … hand the bytes to a sixel decoder (like a new `tsm_vte_set_sixel_cb`). the more tricky part would probably be the drawing part though, since it'll be needed for each video backend. sixel would probably be easier to add than the kitty graphics protocol". — [comment](https://github.com/kmscon/kmscon/issues/138#issuecomment-5081677016)
- jholt0147 posted two patches on 2026-08-29 (written with Claude): `0001-libtsm-sixel-decoding-and-image-placement.patch` and `0002-kmscon-rgba-blit-and-sixel-wiring.patch`. The poster says the result "does work with the drm2d backend and bbulk renderer with some artifacting", tested with elinks and img2sixel. — [comment](https://github.com/kmscon/kmscon/issues/138#issuecomment-5459208404)
- aaronsb announced forks of kmscon and libtsm on 2026-10-22. Their goals are SGR 4:x underline styles, grapheme clusters with HarfBuzz, colour emoji, sixel and kitty graphics. "most of the implementation is written with AI coding agents under my review." The stated intent was "to offer this work upstream later, in reviewable pieces". — [comment](https://github.com/kmscon/kmscon/issues/138#issuecomment-6353959060)
- aaronsb on 2026-10-23 posted photos of sixel working, and on 2026-10-26 wrote "Kitty is now functional, as is the hw accel path for it." — [kmscon#138](https://github.com/kmscon/kmscon/issues/138#issuecomment-6406460198)
- kdj0c replied on 2026-10-26 with the upstream plan: "I plan to convert it [libtsm] to rust, using the vte crate (the one alacritty is using) … I'll probably also merge it with kmscon … I want to convert kmscon to rust later too, but that will take time." He also asked how images would work with multi-monitor "scaled" mode, where cell pixel sizes differ per display. — [comment](https://github.com/kmscon/kmscon/issues/138#issuecomment-6411874165)
- On 2026-11-06 aaronsb said he had moved to a new all-Rust console, VTium, and "left my fork of kmscon with the sixel and kitty enhancements if they'd be helpful for anyone." He did not say he would still send the work upstream. — [comment](https://github.com/kmscon/kmscon/issues/138#issuecomment-6690478463)
- PR #612, "Convert libtsm to rust, and link it statically with kmscon" (kdj0c), was merged 2026-11-20. Its commit message says "libtsm 5 is now written in Rust and no longer provides a C library", and "a single struct tsm_vte owns the screen, and tsm_vte_render() returns cells with resolved RGB colors". The PR contains no sixel, kitty or image work. — [kmscon#612](https://github.com/kmscon/kmscon/pull/612)
- Release notes v10.0.0 through v11.0.0-rc.1 (16 Dec) never mention sixel, kitty graphics, images or OSC graphics. v11.0.0-rc.1 items: TOML config, Pango removed, libtsm rewritten in Rust, lockscreen, per-VT config, software cursor, systemd-ask-password, OpenGL renderer refactor. v10.1.x items: per-monitor mode and rotation, terminfo `Tc`/`setrgbb`/`setrgbf`/cursor shape, F13–F24. v10.0.x items: libseat default, D-Bus, blink, `tsm_screen_draw2()` drawing refactor, "launch-gui: add a small delay before running the command". — [kmscon releases](https://github.com/kmscon/kmscon/releases)
- aaronsb/kmscon fork README: "**This is a fork** working toward images, colour emoji and styled underlines on the console." It has sixel and kitty graphics decoded by a separate `kmscon-image-helper` process running as the session user (needs libpng and zlib). It has no releases and is built and tested in a container with `make test`. tmux passthrough is not mentioned. — [aaronsb/kmscon](https://github.com/aaronsb/kmscon)
- VTium is "a terminal that runs on the Linux console", written in Rust, whose "code began as a port of kmscon and libtsm". It supports sixel, the kitty graphics protocol and iTerm2 inline images, plus colour emoji and multi-display. It is alpha (0.1.0-alpha.15.1), packaged only on the AUR, has 16 stars, and its code is LLM-written. — [vtium/vtium](https://github.com/vtium/vtium)
- Other DRM consoles with sixel: yaft-drm, a DRM/KMS fork of yaft, "Renders Sixel graphics for tools such as brow6el" and is packaged in COPR `greg-at-redhat/brow6el` for Fedora 43 and RHEL 10+. Its page lists `yaft-drm -c "tmux new -s Console"` as a use case. — [yaft-drm](https://gprocunier.github.io/yaft-drm/)

### Inferences
- Upstream will probably not get graphics soon. The developer has declined the work, the C libtsm that all the existing patches target has just been replaced by a Rust libtsm 5 in v11, and the most complete fork's author has moved to VTium. Any C patch against 10.1.3 / libtsm 4.8 is now a dead end that won't merge upstream.
- The Rust rewrite on the vte crate (the same parser alacritty uses) may make DCS/APC handling easier to add later, but nobody upstream has committed to it.
- For "inline images in a terminal on the console today", the realistic options are: (a) the aaronsb kmscon fork (unreleased, C, built against its own libtsm), (b) VTium (alpha, Rust, AUR only), (c) yaft-drm (sixel, Fedora COPR, simple). None of them is a Fedora package.

### Gaps
- I did not search the libtsm repos (kmscon/libtsm, Aetf/libtsm) for sixel issues because the GitHub API rate limit was hit. Issue #138 shows that the related libtsm discussion took place in the kmscon tracker.
- I did not check whether the aaronsb fork has been rebased past #612 (Rust libtsm), or when it was last committed to; the page did not show a commit date.
- I found no LWN or Phoronix coverage of kmscon graphics support.

## Extension/plugin mechanism: can graphics be a module?

### Takeaway
kmscon does have loadable modules (`mod-*.so` in `/usr/lib64/kmscon`), but they only provide font backends (psf, unifont, freetype, pango), the drm3d video backend and the gltex renderer. There is no hook for escape sequences or overlays. Graphics need changes in three places: the libtsm parser and screen model (DCS today is parsed but its contents are thrown away), the kmscon render layer (bbulk/gltex), and each video backend's blit path. A drop-in module cannot do this.

### Cited Findings
- On this machine, `rpm -ql kmscon` lists `/usr/lib64/kmscon/mod-psf.so` and `mod-unifont.so`. `mod-freetype.so` comes from `kmscon-freetype`. Fedora also ships `kmscon-pango` (`mod-pango.so`) and `kmscon-gl` (`mod-drm3d.so`, `mod-gltex.so`); neither is installed here. — local `rpm -ql`, `rpm -qf`; [Fedora kmscon.spec](https://src.fedoraproject.org/rpms/kmscon/raw/rawhide/f/kmscon.spec)
- Upstream `src/render/meson.build` builds `render.c` and `bbulk.c` as a static library and builds `mod-gltex` as a `shared_module` (`gltex.c`, `mod_gltex.c`, shaders). Video options are `video_fbdev`, `video_drm2d` and `video_drm3d`; font options are `font_psf`, `font_unifont` and `font_freetype`. — [src/render/meson.build](https://github.com/kmscon/kmscon/blob/main/src/render/meson.build); [meson.build](https://github.com/kmscon/kmscon/blob/main/meson.build)
- libtsm C (Aetf/libtsm `develop`, the 4.x line that Fedora ships) has DCS parser states (`STATE_DCS_ENTRY`, `STATE_DCS_PARAM`, `STATE_DCS_INT`, `STATE_DCS_PASS`, `STATE_DCS_IGNORE`), but the actions do nothing: `case ACTION_DCS_START: break; case ACTION_DCS_COLLECT: break; case ACTION_DCS_END: break;`. OSC is collected into a fixed 128-byte buffer (`#define OSC_MAX_LEN 128`) and passed to an `osc_cb`. That buffer is far too small for kitty graphics, which in tmux arrives wrapped in passthrough DCS, or for APC payloads. — [Aetf/libtsm src/tsm/tsm-vte.c](https://github.com/Aetf/libtsm/blob/develop/src/tsm/tsm-vte.c) (lines ~71–118, 2215–2220)
- The README mentions no "extensions" at all. Its optional-dependency sections are Video, Fonts, Seats and Terminfo; the backends are chosen at build time with meson options. — [kmscon README](https://github.com/kmscon/kmscon/blob/main/README.md)
- After #612, plugins resolve `tsm_*` symbols from the statically linked kmscon binary, and the API is `tsm_vte_render()` returning cells with resolved RGB. The interface between screen model and renderer is still a cell table. — [kmscon#612](https://github.com/kmscon/kmscon/pull/612)

### Inferences
- A graphics "module" is not possible within the current design. The module interface is for font and video/renderer backends, and image data has to be captured in the VT parser (libtsm), which since v11 is compiled into the kmscon binary.
- kdj0c's "only supports a table of cells" is the main architectural obstacle. Images need a separate placement layer (position in cells, pixel offset, scroll with text, clear on overwrite), and every renderer has to composite it.

### Gaps
- I did not read the module loader source in detail (`kmscon_module.c` did not exist at the path I tried; modules are handled in other files).

## Architecture and effort estimate (LOC, comparable projects)

### Takeaway
A minimal sixel proof of concept for kmscon 10.x and libtsm 4.x is about 1,000 added lines (jholt's patches: ~740 in libtsm, ~290 in kmscon), working only on drm2d/bbulk and with artifacts. A version good enough for daily use (scrolling, overwrite/erase semantics, gltex/drm3d path, multi-monitor scaling, kitty protocol, tmux interplay) is much bigger: aaronsb needed a fork that rebuilt the screen model and render path. Since v11 the libtsm side would also have to be rewritten in Rust. For a single user this is feasible as a private patch on top of the Fedora RPM, but it is not a small extension, and it would have to be maintained against a fast-moving upstream that has just rewritten the parser.

### Cited Findings
- jholt0147's libtsm patch touches `libtsm-int.h`, `libtsm.h`, `libtsm.sym`, `meson.build`, `tsm-screen.c`, `tsm-vte.c` and adds new `tsm-sixel.c`/`tsm-sixel.h`: +738/−1 lines. — [0001 libtsm patch](https://github.com/user-attachments/files/31578489/0001-libtsm-sixel-decoding-and-image-placement.patch) (counted locally with grep on the diff)
- The kmscon patch touches `render/bbulk.c`, `render/text.c|h`, `terminal.c`, the drm2d and fbdev `*_render.c`/`*_video.c`/`*_internal.h` files, `video/video.c|h|_internal.h` and `tests/test_bbulk.c`: +292/−0. It adds an RGBA blit to the video layer and does not touch drm3d/gltex. — [0002 kmscon patch](https://github.com/user-attachments/files/31578486/0002-kmscon-rgba-blit-and-sixel-wiring.patch); scope confirmed by the poster ("drm2d backend and bbulk renderer with some artifacting") in [comment](https://github.com/kmscon/kmscon/issues/138#issuecomment-5459208404)
- Reference sizes: foot's `sixel.c` is 2,228 lines; libsixel's decoder `src/fromsixel.c` is 1,164 lines. — [foot sixel.c](https://codeberg.org/dnkl/foot/src/branch/master/sixel.c); [libsixel fromsixel.c](https://github.com/saitoha/libsixel/blob/master/src/fromsixel.c) (counted with `wc -l`)
- aaronsb's description of what a complete approach needs: a new frame API with per-display change tracking, images stored once in libtsm and placed "in cells plus the pixel offset", each display drawing scaled by its own cell size, and cell pixel size reported via TIOCSWINSZ and XTWINOPS. The last point matters because tools like chafa, timg and mpv `--vo=sixel` query it. — [comment](https://github.com/kmscon/kmscon/issues/138#issuecomment-6425279195)
- The libtsm C VTE file is 3,323 lines; the DCS hooks exist but are empty, so sixel bytes would be captured at `ACTION_DCS_*`. — [tsm-vte.c](https://github.com/Aetf/libtsm/blob/develop/src/tsm/tsm-vte.c)

### Inferences
- Rough work split: (1) libtsm: collect DCS `q` payloads, decode sixel (~600–1,200 LOC, or call libsixel), and store image placements anchored to cells that scroll, erase and resize. (2) kmscon: the renderers composite RGBA rectangles after drawing text. bbulk/drm2d is a straightforward CPU blit; gltex/drm3d needs texture upload plus a quad shader. (3) Report pixel sizes in TIOCSWINSZ `ws_xpixel`/`ws_ypixel` and in XTWINOPS `CSI 14t`/`16t`, plus sixel in DA1 (`4`), so clients and tmux detect support.
- Video in a tmux pane over sixel means full-frame re-encode and re-decode for every frame (for example mpv `--vo=sixel` or `--vo=kitty`). A CPU-blit console with an unoptimised decoder will give a low frame rate. The proof-of-concept patches were tested only on still images.
- Effort for us: applying jholt's patches to the Fedora 10.1.3 and libtsm 4.8.1 SRPMs is maybe a day of work, for a fragile result (artifacts, drm2d only). A solid, upstreamable version is weeks of work and would now have to target the Rust libtsm. That conflicts with the AGENTS.md principles "few moving parts" and "prefer Fedora packages".

### Gaps
- I could not verify the quality of jholt's patches (scrolling and erase behaviour, security of the decoder) or of aaronsb's fork, only their size and the authors' own claims.
- I found no frame-rate data for video over sixel on any DRM console.

## Fedora 10.1.3 package versus upstream

### Takeaway
Fedora's kmscon 10.1.3 is plain upstream v10.1.3 with one freetype patch. It is built against the system C libtsm 4.8.1 (not the Rust libtsm of v11), with fbdev and libseat disabled and the GL path split into `kmscon-gl`. Nothing Fedora-specific adds graphics.

### Cited Findings
- Spec: `Version: 10.1.3`, `Source: %{url}/archive/v%{version}/...`, a single `Patch1: 0001-freetype-disable-fontconfig-home-cache.patch`, `BuildRequires: libtsm-devel >= 4.8.0`, `%meson -Dvideo_fbdev=disabled -Dlibseat=disabled`. Subpackages: `pango` (mod-pango.so), `freetype` (mod-freetype.so), `gl` (mod-drm3d.so, mod-gltex.so). — [Fedora kmscon.spec (rawhide)](https://src.fedoraproject.org/rpms/kmscon/raw/rawhide/f/kmscon.spec)
- Installed: `kmscon-10.1.3-3.fc45` (built 2026-12-10), `kmscon-freetype`, `libtsm-4.8.1-1.fc45`. `kmscon-gl` and `kmscon-pango` are not installed, so this machine uses drm2d with CPU rendering (bbulk). The installed files include `/usr/bin/kmscon-launch-gui`. — local `rpm -qi`, `rpm -ql`, `rpm -q`
- Upstream v10.1.3 (02 Dec) is a backport release: redraw after a failed pageflip, no plane duplication across displays, a shared hardware cursor fix, and a D-Bus fix. — [kmscon releases](https://github.com/kmscon/kmscon/releases)
- Because the machine runs drm2d/bbulk, jholt's proof of concept (drm2d plus bbulk only) would match the installed configuration. — inference from the two findings above, see [comment](https://github.com/kmscon/kmscon/issues/138#issuecomment-5459208404)

### Inferences
- When Fedora moves to v11, libtsm will be built into kmscon from Rust (`cargo`/rustc ≥1.85 needed per #612), the separate libtsm package will no longer be used by kmscon, and any C libtsm patch stops applying.

### Gaps
- Whether Fedora's tmux 3.8 is built with `--enable-sixel` is not confirmed. The binary contains the string "sixel" five times (`grep -c -a -i sixel /usr/bin/tmux`), which suggests sixel support is compiled in, but I did not confirm it from the spec or with `tmux display -p '#{client_termfeatures}'` on a sixel-capable client.

## What the README actually says about "video" and "extensions", and related features (setBackground/setForeground, DRM handover)

### Takeaway
The user's memory of "video and extensions" most likely comes from two README parts. One is the "Optional dependencies → Video" section, which is about video *output backends* (drm2d, drm3d, fbdev). The other is the "GUI application" section, which documents `kmscon-launch-gui` (e.g. `kmscon-launch-gui cage -- mpv test.mp4`). The README never uses the word "extensions". kmscon cannot show video inside its own terminal or a tmux pane. Video works only by handing the whole DRM device to a separate GUI program (full screen, the terminal is hidden), driven by private OSC sequences `setBackground`/`setForeground`, which have tmux passthrough built in.

### Cited Findings
- README "Video" (optional dependencies): "For video output at least one of the following is required: … For unaccelerated drm output the "libdrm" library … For accelerated video output via OpenGLESv2 … libdrm, libgbm, egl, glesv2 … For framebuffer video output the kernel headers". — [README](https://github.com/kmscon/kmscon/blob/main/README.md)
- README "GUI application": "As kmscon is already using the GPU, starting a Desktop environment, or a graphic application won't work … There is a script, kmscon-launch-gui that put kmscon in the background, and is able to start a gui application. For some application like mpv, you need an additional wayland compositor, or the keyboard input won't work." Examples: `kmscon-launch-gui kmscube -c 100` and `kmscon-launch-gui cage -- mpv test.mp4`. README "Seats": "kmscon-launch-gui won't work to launch another GUI that uses libseat, as the seat is already in use." The page does not mention extensions, setBackground/setForeground, images, sixel or plugins. — [README](https://github.com/kmscon/kmscon/blob/main/README.md)
- `/usr/bin/kmscon-launch-gui` (installed, 10.1.3) is a POSIX sh script. It sends `printf '\033]setBackground\a'`, or under tmux the passthrough form `printf '\033Ptmux;\033\033]setBackground\a\033\\'` (checked via `$TERM_PROGRAM`). It then sleeps 0.2 s "to release drm master", runs `"$@"`, waits until the user is back on the original VT (inotifywait on `/sys/class/tty/tty0/active` if available), and sends `]setForeground` the same way. — local file `/usr/bin/kmscon-launch-gui`
- Issue #406, "mpv video playback not working in kmscon (DRM)": kdj0c explained that mpv needs Wayland/X11 or `/dev/tty`, and kmscon cannot forward tty input while in background mode. The working recipe is `export LIBSEAT_BACKEND=noop; kmscon-launch-gui cage -- mpv *.mp4`. Closed 2026-06-11 referencing PR #422 (presumably the README addition). — [kmscon#406](https://github.com/kmscon/kmscon/issues/406)
- Open issue #604: "VT switching stops working after a GUI started with kmscon-launch-gui exits (VT mode left at VT_AUTO)". — [kmscon#604](https://github.com/kmscon/kmscon/issues/604)
- Open issue #164: "return to foreground mode automatically if all children died". — [kmscon#164](https://github.com/kmscon/kmscon/issues/164)
- v10.1.0: "deactivating the terminal and input in background mode". v10.0.0: "launch-gui: add a small delay before running the command"; clearing the cursor plane before dropping DRM master. v11.0.0-rc.1: checking for errors when dropping DRM master. — [kmscon releases](https://github.com/kmscon/kmscon/releases)
- Fedora builds with `-Dlibseat=disabled`, so on this machine the README's libseat caveat for launch-gui doesn't apply in the same way (kmscon does its own VT handling). — [Fedora kmscon.spec](https://src.fedoraproject.org/rpms/kmscon/raw/rawhide/f/kmscon.spec)

### Inferences
- launch-gui is a full-screen DRM handover: kmscon releases DRM master and the GUI owns the display. It cannot draw "in a tmux panel" and does not work over SSH, because the remote side has no kmscon to hand over. Because the OSC is passed through tmux, it can be triggered from inside a tmux pane on the local console.
- For "video in a tmux pane, also over SSH", the only route through kmscon itself would be a sixel/kitty-capable terminal (none upstream). Without that, the only option is text-cell video (mpv `--vo=tct`, `--vo=caca`/chafa-style ANSI art), which works in upstream kmscon, in tmux and over SSH with no changes.

### Gaps
- I did not read PR #422 itself to confirm it was the README "GUI application" addition.
- I found no upstream statement on whether `setBackground`/`setForeground` is a stable, documented interface (it is not in the man page; I searched the kmscon.conf(5) output only for renderer options).
