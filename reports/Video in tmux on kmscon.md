# Augment kmscon, don't extend it

kmscon 10.1.3 cannot draw pixels inside a terminal, and it cannot be "easily extended" to do so. Its module system only covers fonts and video backends. Images would need changes to the parser, the screen model and every renderer. Upstream has just rewritten that parser in Rust, so any C patch you write today is a dead end. The best plan has three layers. **First, use text-cell rendering, which works today in kmscon, in tmux and over SSH.** `mpv --vo=tct` is already installed. `chafa` (stills) and optionally `ncplayer` (sharper video) are one `dnf install` away. **Second, when you want real pixels, add one Fedora package, `foot`, and run it under the already-installed `cage` through `kmscon-launch-gui`, attached to the same tmux session.** Fedora's tmux 3.8 already supports sixel, and so does foot. **Third, for full-fidelity Chromium or video, keep the full-screen `kmscon-launch-gui cage -- chromium` path the repo already uses for mpv.** A "Chromium in a tmux pane over SSH" option exists only at text-cell resolution: Browsh with Fedora's Firefox, or the beta term.everything with Fedora's Chromium. Both are usable for a quick look at a JavaScript-heavy page, not for daily browsing. The one turnkey Chromium-in-terminal tool, Carbonyl, ships an unpatched Chromium 111 and should not touch the open web.

## The "video and extensions" in the README is a full-screen handover, not an extension API

The README never uses the word "extensions". What you probably saw are two sections. One is the "Video" optional-dependencies section, which is about *output backends* (drm2d, drm3d, fbdev). The other is the "GUI application" section, which documents `kmscon-launch-gui`, for example `kmscon-launch-gui cage -- mpv test.mp4` ([kmscon README](https://github.com/kmscon/kmscon/blob/main/README.md)). That script sends a private `OSC setBackground` to kmscon, already wrapped for tmux passthrough. kmscon then drops DRM master, the GUI program takes over the whole screen, and `OSC setForeground` brings kmscon back afterwards (verified locally in `/usr/bin/kmscon-launch-gui`). For mpv, the upstream fix is `LIBSEAT_BACKEND=noop kmscon-launch-gui cage -- mpv *.mp4`, because mpv needs a compositor to get keyboard input ([kmscon#406](https://github.com/kmscon/kmscon/issues/406)). There are two open bugs worth knowing about: VT switching can break after the GUI exits ([#604](https://github.com/kmscon/kmscon/issues/604)), and kmscon does not return to the foreground on its own when the child exits ([#164](https://github.com/kmscon/kmscon/issues/164)). This repo already uses the mechanism (`packages.txt` lists mpv and cage for it, and `tmux.conf` sets `allow-passthrough on`). But it is a handover, not a pane, and it means nothing over SSH.

Making kmscon itself draw images is a different matter. **The only tracker item, sixel issue #138, has been open since 2020.** In March 2026 the main developer wrote that libtsm "only supports a table of cells, so adding Sixel (or the Kitty image protocol…) will require rewriting most of libtsm, and a large part of the rendering in kmscon… a huge task that I won't commit to" ([comment](https://github.com/kmscon/kmscon/issues/138#issuecomment-4060156096)). The loadable `mod-*.so` modules provide only font backends, drm3d and gltex. In the C libtsm that Fedora ships, the DCS parser states exist but their actions are empty, and OSC payloads are capped at 128 bytes ([tsm-vte.c](https://github.com/Aetf/libtsm/blob/develop/src/tsm/tsm-vte.c)). People have tried. A proof of concept posted to #138 adds about 1,030 lines (+738 libtsm, +292 kmscon) and "does work with the drm2d backend and bbulk renderer with some artifacting" ([comment](https://github.com/kmscon/kmscon/issues/138#issuecomment-5459208404)). That happens to match this machine, which has no `kmscon-gl` and so runs drm2d/bbulk. But PR #612 then replaced C libtsm with a Rust libtsm 5 compiled into kmscon, and it shipped in v11.0.0-rc.1 with no graphics work ([#612](https://github.com/kmscon/kmscon/pull/612)). **Once Fedora moves to v11, every C patch stops applying.** The most complete fork (aaronsb/kmscon, with sixel and kitty) is unreleased, and its author has moved on to VTium, an alpha Rust console available only on the AUR ([aaronsb/kmscon](https://github.com/aaronsb/kmscon), [VTium](https://github.com/vtium/vtium)). yaft-drm does sixel on DRM, but only from a one-person Copr ([yaft-drm](https://gprocunier.github.io/yaft-drm/)). The classic fbdev terminals cannot run here at all, because this machine has no `/dev/fb*` (verified locally). Patching kmscon fails "few moving parts" and "prefer Fedora packages" on every count.

## Text cells already deliver video and images in kmscon, tmux and SSH

The Pareto option needs nothing new. tmux passes truecolor through because `tmux.conf` already sets `terminal-features kmscon*:RGB`. Half-block video is plain text, so it behaves the same in a local pane, a remote pane and a pane reached over SSH. **`mpv --vo=tct` gives 1×2 "pixels" per cell, keeps audio and the normal mpv controls, and sizes itself to the pane** ([mpv vo.rst](https://raw.githubusercontent.com/mpv-player/mpv/master/DOCS/man/vo.rst)). A local test on this machine measured the raw stream at a 200×60 cell size. It was about **404 KB per frame (≈10 MB/s at 24 fps)**. But when mpv runs inside tmux, what tmux actually sends to an attached client was only **47–78 KB per frame (≈1–2 MB/s)**, because tmux diffs cells and merges redraws. gzip shrank that by another 5–8×. The practical rule for SSH: always run the player inside the *remote* tmux, and add `ssh -C` on slow links. The man page also warns that tct output is not synchronised with mpv's other terminal output, hence `--really-quiet`.

For more detail, use finer Unicode blocks: octants (2×4) and sextants (2×3) beat half-blocks. **`ncplayer -b oct` is the only Fedora-packaged player with octant/sextant blitters** ([ncplayer(1)](https://man.archlinux.org/man/ncplayer.1.en)). That gives roughly 4× the pixel count of tct in the same pane. The trade-offs are no audio and the whole notcurses stack. For still images, chafa 1.18.3 is the best text renderer, with sextants, octants (since 1.16), symbol mixing and dithering ([chafa man](https://hpjansson.org/chafa/man/), [chafa#201](https://github.com/hpjansson/chafa/issues/201)). Fonts are not a blocker here. A local `fc-list` check shows that **Cascadia Code NF, kmscon's first font, covers half/quadrant blocks, braille, sextants (U+1FB00–) and octants (U+1CD00–)**, and Unifont Upper backs it up. What remains unverified is the actual look on kmscon: whether its freetype engine leaves hairline gaps between block glyphs, and whether its CPU renderer keeps up with 12k changing cells at 24 fps.

```sh
sudo dnf install chafa notcurses-utils           # mpv is already installed
mpv --vo=tct --really-quiet --profile=sw-fast --vo-tct-buffering=frame file.mkv
mpv --vo=tct --really-quiet --vo-tct-256 --vf=fps=12 file.mkv     # slow SSH link
chafa -f symbols -c full -w 9 picture.png                         # stills, auto symbol set
ncplayer -b oct -s stretch -q file.mkv                            # sharper, silent
```

## Chromium in a pane exists only at text-cell resolution, and only one candidate is safe-ish

All the candidates for "a real browser engine inside a tmux pane" render to blocks or symbols. On kmscon, page text is unreadable unless you zoom the page. The table compares them.

| Option | Engine | Works on kmscon/tmux/SSH | Video | Packaging | Verdict |
|---|---|---|---|---|---|
| term.everything + `chromium` | Fedora Chromium 159 | Yes, via chafa symbols | Yes (demoed) | 7 MB binary; chromium and chafa in Fedora | Beta; best "Chromium-class" fit |
| Browsh | Fedora Firefox 162 | Yes, half-blocks + real text | Crude | Go binary, not in Fedora | Patched engine; release from 2024 |
| Carbonyl | Chromium **111** (2023) | Yes | Yes (h.264) | npm/docker | Abandoned; unsafe |
| Carboxyl | Servo | Yes; sharper with sixel/kitty | **No** | cargo / AUR | Maintained; not Chromium-class |
| awrit fork | Chromium/Electron | No: kitty only, not tmux | Yes | curl installer | Sharp, but outside the goal |
| `kmscon-launch-gui cage -- chromium` | Fedora Chromium 159 | Full screen only, no SSH | Full quality | All Fedora | The fidelity fallback |

term.everything is a small Wayland compositor that renders its windows into the terminal through chafa. It can host any Wayland app, including Fedora's own patched Chromium or Firefox. It has been shown running a browser over SSH and playing a film, but the author calls it beta: "some or most apps may fail or crash." The last release was December 2025 ([term.everything](https://github.com/mmulet/term.everything), [releases](https://github.com/mmulet/term.everything/releases)). Browsh drives headless system Firefox and draws half-blocks with real text glyphs. It has commits from December 2026, but its last release is from January 2024, and it enforces a Firefox version check that may reject Firefox 162 ([browsh](https://github.com/browsh-org/browsh), [firefox.go](https://github.com/browsh-org/browsh/blob/master/interfacer/src/browsh/firefox.go)). Carbonyl is technically the slickest, at 60 fps and 0% idle CPU. But its last release was in February 2023 and it pins `chromium/src.git@111.0.5511.1`, about 48 major versions behind Fedora ([.gclient](https://github.com/fathyb/carbonyl/blob/main/chromium/.gclient)). Its maintained successor, Carboxyl, moved to Servo and has media turned off ([carboxyl](https://github.com/carboxyl-rs/carboxyl)). **No Chromium-based tool renders natively to sixel.** So even with foot, the in-pane browser stays at symbol resolution, unless you take kitty plus awrit and give up tmux.

## Graphics come cheapest from foot under cage, sharing your tmux session

When text cells are not enough, change the *outer terminal*. Over SSH the outer terminal is what matters anyway: tmux on the remote host stores sixel and re-sends it to whatever client is attached. **Fedora's tmux 3.8 is built with sixel. The binary has `sixel_parse`, `tty_cmd_sixelimage` and `screen_write_sixelimage`, and `tmux display -p '#{sixel_support}'` prints `1`** (verified locally). tmux keeps each image tied to its pane, crops it on scroll and drops it when text overwrites it. There is a cap of 20 images for the whole server ([tmux image.c](https://raw.githubusercontent.com/tmux/tmux/3.8a/image.c)). foot 1.28.0 is in Fedora. It has had stable sixel since 1.2.0, needs no GL or Python, and ships `/usr/share/foot/themes/catppuccin-mocha` (verified locally), so the theme is consistent at no extra cost ([foot](https://codeberg.org/dnkl/foot), [CHANGELOG](https://codeberg.org/dnkl/foot/raw/branch/master/CHANGELOG.md)). It does not speak the kitty protocol ([ucs-detect](https://ucs-detect.readthedocs.io/sw_results/foot.html)). One catch: **Fedora's mpv 0.41 has no `--vo=sixel`** (`mpv --vo=help` lists kitty, tct, caca and drm). Use `timg -ps` for sixel video, or `chafa -f sixels` for stills.

The hybrid adds exactly one package, and kmscon stays the boot, login and rescue console. A tmux key opens foot full-screen under cage and attaches it to the *same* session. Detaching returns you to kmscon. If it turns out you live in that mode, the next step is autologin on tty1 with `exec cage -s -- foot -e tmux new -A -s main`, keeping kmscon on another VT. cage's `-s` is what keeps Ctrl+Alt+Fn working ([cage(1)](https://raw.githubusercontent.com/cage-kiosk/cage/master/cage.1.scd)). kitty 0.48.2 is the only Fedora-packaged way to get the kitty protocol, and it pulls in Python and X11 libraries. Choose it only if you need awrit or `mpv --vo=kitty`. Even then, kitty images inside tmux 3.8 depend on passthrough and do not follow panes. tmux master adds native kitty graphics where "images now scroll with pane content", but 3.9 is unreleased, and Fedora will need to pass the renamed `--enable-images` flag ([tmux CHANGES](https://raw.githubusercontent.com/tmux/tmux/master/CHANGES)).

```sh
# packages.txt: add  foot  (plus chafa, timg as wanted)
sudo dnf install foot timg
```

```ini
# ~/.config/foot/foot.ini  (untested sketch)
[main]
include=/usr/share/foot/themes/catppuccin-mocha
font=Cascadia Code NF:size=12
```

```tmux
# tmux.conf additions (untested)
set -as terminal-features ",foot*:RGB:sixel"
set -s input-buffer-size 104857600   # large sixel frames exceed the default; see tmux discussion #4583
# Alt-g: hand the GPU to cage+foot on the same session. new-window keeps the pane visible,
# so the setBackground passthrough reaches kmscon (allow-passthrough on only passes visible panes).
bind -n M-g new-window -n gfx "LIBSEAT_BACKEND=noop kmscon-launch-gui cage -s -- foot tmux attach"
```

The `input-buffer-size` value follows Yazi's advice, which exists to stop tmux dropping images over 1 MiB ([Yazi](https://yazi-rs.github.io/docs/image-preview), [tmux#4583](https://github.com/orgs/tmux/discussions/4583)). The option exists in the local `man tmux`.

## What was verified here and what still needs hands-on testing

These were checked on this machine. Package versions: kmscon 10.1.3 drm2d without GL, libtsm 4.8.1, tmux 3.8, mpv 0.41.0, and cage 0.3.1 already installed. foot, chafa, timg and notcurses-utils are available but not installed. tmux reports `sixel_support` as 1 and `allow-passthrough on`. The kmscon binary has no sixel strings. mpv has no sixel VO. There is no fbdev device. Cascadia Code NF covers the sextant and octant glyphs. The launch-gui script handles tmux passthrough. The tct bandwidth figures come from a synthetic test source run in a detached tmux pane, not inside kmscon.

None of the following has been run: tct, ncplayer or chafa *on the kmscon display* (glyph seams, redraw speed); the `M-g` hybrid, including whether launch-gui's wait-for-VT logic and cage/wlroots seat handling cooperate (the README warns that libseat GUIs fail under launch-gui, and #406's `LIBSEAT_BACKEND=noop` is the documented workaround); foot sixel through tmux on this box; term.everything on a bare console with no host compositor; Browsh against Firefox 162; and any frame-rate or bandwidth figure over a real SSH link. No source anywhere publishes fps numbers for sixel or kitty video inside tmux.

## Conclusion

| Rank | Approach | Cost | Covers |
|---|---|---|---|
| 1 | Text cells: mpv tct (+ chafa, ncplayer) | 0–2 Fedora packages | Video and images in any pane, local or SSH |
| 2 | Full-screen handover: `kmscon-launch-gui cage -- chromium` / `mpv` | `chromium` only | Real browsing and full-quality video, local only |
| 3 | Hybrid foot under cage on the same tmux session | `foot` (+ timg) | Sixel images/video in panes, also for remote tmux |
| 4 | term.everything + Fedora chromium, or Browsh + Firefox | Non-Fedora binary | Browser in a pane at symbol resolution, over SSH |
| — | Patch kmscon, kitty/awrit, Carbonyl, yaft-drm | High or unsafe | Not recommended now |

The question "which console?" matters less than it seems. Over SSH, image quality is decided by the terminal at the far end. Locally, kmscon can stay the boring, reliable base while foot is something you switch into, not a replacement. So the real long-term bet is on tmux, not kmscon. Once tmux 3.9's native kitty images (which scroll with their pane) reach Fedora, any kitty-capable client gets correct per-pane images with no passthrough workarounds. Revisit then. Also revisit if kmscon v11's Rust parser ever gains DCS/APC hooks, but nobody upstream has committed to that. Until then, a browser in a pane is something for glancing at a page, and real browsing is one key away in full-screen cage.
