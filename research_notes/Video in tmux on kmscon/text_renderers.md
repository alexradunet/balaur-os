# Text-based (character-cell) video and image renderers for kmscon + tmux + SSH

Context checked locally on this machine (Fedora 45, 2026-12-17): mpv 0.41.0-10.fc45, kmscon 10.1.3, tmux 3.8, libcaca 0.99beta20 installed; chafa / timg / notcurses-utils NOT installed but available. kmscon config: `font-engine=freetype`, `font-name=Cascadia Code NF,Noto Emoji,Unifont,Unifont Upper`. tmux.conf already sets `terminal-features kmscon*:RGB` (truecolor passes through tmux). Local measurements are marked "[local test]" and were made with `mpv --no-config --vo=tct ... av://lavfi:testsrc2` (synthetic content) on a Ryzen AI 9 HX 370.

## 1. mpv --vo=tct: options, resolution, cost, tmux/SSH behaviour

### Takeaway
`mpv --vo=tct --really-quiet` is the simplest path and it is already installed. It only offers half-blocks (1x2 "pixels" per cell), so a 200x60 pane gives a 200x120 image. It sends every cell of every frame (about 33 bytes per cell in truecolor), so the raw stream is very heavy. Inside tmux, tmux's own cell diffing and redraw coalescing cut what reaches the client a lot.

### Cited Findings
- tct is a "Color Unicode art video output driver that works on a text console". It uses truecolor by default and has a 256-colour option. The man page says: "Since mpv 0.30.0, you may need to use --profile=sw-fast to get decent performance." — local `man mpv` (mpv 0.41.0), same text as [mpv vo.rst](https://raw.githubusercontent.com/mpv-player/mpv/master/DOCS/man/vo.rst)
- Warning in the man page: "the TCT image output is not synchronized with other terminal output from mpv, which can lead to broken images. The options --terminal=no or --really-quiet can help with that." — local `man mpv`; [vo.rst](https://raw.githubusercontent.com/mpv-player/mpv/master/DOCS/man/vo.rst)
- `--vo-tct-algo=half-blocks|plain`. The default `half-blocks` "Uses Unicode LOWER HALF BLOCK character to achieve higher vertical resolution". `plain` "Uses spaces. Causes vertical resolution to drop twofolds". No quadrant, sextant or octant mode exists. — local `man mpv` / `mpv --list-options` (0.41.0)
- `--vo-tct-buffering=pixel|line|frame` (default `line`): "sending frames in one chunk might help with tearing of the output". — local `man mpv`. The option came in with the commit "vo_tct: add --vo-tct-buffering option" (March 2024), so it appeared around mpv 0.38. — [git mirror commit](https://git.tjdev.de/mirror/mpv/commit/5a53fa7cad9791fd6f8cfd30ac860af9fade0d3a); [interface-changes](https://git.tjdev.de/mirror/mpv/src/branch/master/DOCS/interface-changes.rst). I did not confirm the exact release version.
- `--vo-tct-width/--vo-tct-height` set the size to assume and "default to 80x25 if the terminal size cannot be determined". `--vo-tct-256=<yes|no>` (default no). — local `man mpv`
- [local test] Raw tct output for a 200x60 cell area: **~404 KB/frame truecolour half-blocks**, ~280 KB/frame with `--vo-tct-256`, ~201 KB/frame with `algo=plain`. At 24 fps truecolour that is about **9.7 MB/s (~78 Mbit/s)** written to the pty. It is about 33 bytes per cell (two full `38;2`/`48;2` SGRs each), so mpv does no inter-frame delta.
- [local test] Inside a detached tmux pane, the tmux server used ~27% of one core while parsing that stream. mpv itself used ~30–55% of one core decoding and scaling 720p to 200x120.
- [local test] **Bytes tmux actually sent to an attached 200x61 client** (captured through a pty): ~47 KB/frame for testsrc2 (mostly static areas) and ~78 KB/frame for a full-motion mandelbrot zoom. Compare ~404 KB/frame raw. gzip of the client stream: about 1.3 MB per 240 frames (testsrc2) and 3.4 MB (mandelbrot). Caveat: the mandelbrot source may not have produced a full 24 fps, so its per-frame figure is approximate.
- caca: Fedora's mpv build lists `caca` as an available VO and `mpv-libs` requires `libcaca.so.0` — local `mpv --vo=help`, `dnf repoquery --requires mpv-libs`. The man page calls it "This driver is a joke." It reserves the keys d/D, a/A, h/H, c/C. — [vo.rst](https://raw.githubusercontent.com/mpv-player/mpv/master/DOCS/man/vo.rst)
- **No sixel VO in Fedora's mpv 0.41**: `mpv --vo=help` lists tct, caca, kitty, drm, but not sixel. `mpv-libs` does not require libsixel (libsixel itself is packaged). — local checks. Kitty VO: `--vo-kitty-use-shm` "works only on the local machine, not over SSH". `--vo-kitty-auto-multiplexer-passthrough` supports tmux and screen. — [vo.rst](https://raw.githubusercontent.com/mpv-player/mpv/master/DOCS/man/vo.rst). kmscon does not support kitty graphics, so this does not apply here.
- mpv 0.36 added vo_kitty — [Phoronix](https://phoronix.com/news/MPV-0.36-Released)
- There is also `--vo=drm` (direct KMS output) — local `mpv --vo=help`. It takes over the display and does not render into a tmux pane.

### Inferences
- Recommended command in a tmux pane: `mpv --vo=tct --really-quiet --vo-tct-buffering=frame --profile=sw-fast <file>`. Use `--vo-tct-256` or `--vf=fps=12` (or `--vf=fps=15`) to cut bandwidth over slow links. With no width/height given, mpv reads the pane size, so it fits a tmux pane automatically.
- With tmux running on the remote host, the SSH stream is tmux's diffed redraw, not mpv's raw output. tmux also coalesces frames for a slow client, so latency degrades into dropped frames rather than a growing backlog. On the measured numbers, 24 fps at 200x60 needs roughly 1–2 MB/s before SSH compression. `ssh -C` should compress it 3–8x (in line with the gzip figures above).
- Without tmux on the remote side (mpv straight into an SSH tty), the full ~10 MB/s stream goes over the wire. Always run mpv inside the remote tmux.
- For ordinary video, a smaller pane is the cheapest lever: bytes scale with cell count.

### Gaps
- I did not test how fast kmscon itself redraws ~12k cells of SGR changes at 24 fps (I could not run inside kmscon from this agent). The risk of tearing or flicker on kmscon is unverified.
- I found no upstream tct changelog entries for 0.39–0.41 beyond the buffering option. tct has no sextant/octant mode as of 0.41.

## 2. chafa, timg, notcurses ncplayer: best perceived resolution with text only

### Takeaway
In text mode, the most detail per cell comes from octants (2x4) and sextants (2x3). Then come quadrants (2x2), then half-blocks (1x2). **ncplayer** (`-b oct` or `-b sex`) is the only packaged tool that plays video with sextant/octant blitters. **timg** plays video, but only with half or quarter blocks. **chafa** is the best still-image renderer (octants since 1.16, symbol mixing, dithering) but does not play video. mpv tct is limited to half-blocks.

### Cited Findings
- ncplayer `-b`: "Blitter, one of ascii, half, quad, sex, oct, braille, or pixel." `-s` scaling: none, hires, scale, scalehi, stretch. `-k` gives direct mode (inline, no alt screen). `-q` hides the frame/timing overlay. Needs "a terminal advertising the rgb terminfo(5) capability" and "a fixed-width font with good coverage of the Unicode Block Drawing Characters." The man page says nothing about audio. — [ncplayer.1.md](https://raw.githubusercontent.com/dankamongmen/notcurses/master/doc/man/man1/ncplayer.1.md)
- At runtime, keys 0–6 switch blitters. If a blitter is not usable, the current one stays. The scale/none modes aim for a 1:1 aspect ratio, so they prefer half over quad/sex/oct/braille. The v3.0.6 man page had no `oct`; it was added later. — [ncplayer man 3.0.17 (Arch)](https://man.archlinux.org/man/ncplayer.1.en); [Ubuntu jammy 3.0.6](https://manpages.ubuntu.com/manpages/jammy/man1/ncplayer.1.html)
- notcurses blitters: 2x1 half blocks; 2x2 quadrants; 3x2 sextants; 4x2 octants; braille "doesn't tend to work out very well for images". "Bad font support can ruin NCBLIT_2x2, NCBLIT_3x2, … NCBLIT_4x2, NCBLIT_BRAILLE". The default blitter is octant "if octants are available (see notcurses_canoctant)", else sextant. — [notcurses_visual(3)](https://man.archlinux.org/man/notcurses_visual.3.en)
- timg `-p`: h (half), q (quarter), k (kitty), i (iTerm2), s (sixel). The default is auto-detect, falling back to quarter. Half blocks are more colour-accurate; quarter blocks give "higher spatial resolution". `-V` uses video directly. `--frames`, `-t<seconds>`. `TIMG_ALLOW_FRAME_SKIP=1` lets timg drop frames on slow remote links. `--color8` for 8-bit colour. The README says tmux "prevents high-resolution images as it filters out the escape codes". timg calls itself useful over SSH. No sextant/octant mode. — [timg README](https://github.com/hzeller/timg)
- chafa `--symbols` classes include `quad, half, hhalf, vhalf, braille, legacy, sextant, wedge, …`. `--format` is one of iterm, kitty, sixels, symbols. `-w` work factor 1–9. `--colors` none/2/8/16/240/256/full ("240-color mode is recommended over the 256-color one"). `--dither` none/ordered/diffusion/noise. The man page says nothing about video. — [chafa man](https://hpjansson.org/chafa/man/)
- chafa 1.8.0 (2021) added "builtins for legacy computer symbols (mainly wedges and sextant blocks)". Latest release is 1.18.3 (2026-09-23). — [chafa NEWS](https://raw.githubusercontent.com/hpjansson/chafa/master/NEWS)
- Octant support was added to chafa in commit c23d8bc (Nov 2024), with the issue closed under the 1.16 milestone. Some sedecimants were skipped because VTE is "confused as to their halfwidth/fullwidth status". — [chafa issue #201](https://github.com/hpjansson/chafa/issues/201). (The online man page's class list did not show `octant`; it may be out of date.)

### Inferences
- Best still images in a tmux pane on kmscon: `chafa -f symbols -c full --symbols block+border+space+sextant+octant -w 9 img.png`, or just `chafa -f symbols` (it auto-picks). Over SSH it works the same way, since it is plain text.
- Best text-only video detail: `ncplayer -b oct -s stretch -q file.mkv` (or `-b sex` if octants look wrong). This is roughly 4x the pixel count of mpv tct for the same pane. But ncplayer has no audio and no seek bar like mpv's, and pulls in the whole notcurses stack. notcurses' terminal detection may not enable octants under tmux/kmscon automatically (unverified), so pass `-b oct` explicitly.
- Packages on Fedora 45: mpv (installed), chafa 1.18.3 (updates), timg 1.6.3 (fedora), notcurses-utils 3.0.17 (fedora, provides /usr/bin/ncplayer). timg and notcurses link libavcodec.so.63 (Fedora's ffmpeg-free). — local `dnf info` / `dnf repoquery`.
- Codec note: Fedora's ffmpeg-free on this machine has H.264 only via `libopenh264` (openh264 installed), plus VP9 and AV1 (dav1d). No native HEVC decoder showed up in `mpv --vd=help`. This applies to all three players, since they share libavcodec.
- Pareto: mpv tct (already installed, has audio, the full mpv UI and yt-dlp integration) covers the 80% case. Adding chafa (small) for images is the cheap upgrade. ncplayer is optional for "higher detail, silent" playback.

### Gaps
- I found no benchmark comparing octant and half-block perceived quality or CPU. I also found no source on how ncplayer behaves inside tmux.
- I did not verify whether chafa 1.18's `--symbols` accepts the literal tag `octant` (online docs did not list it; the issue says it was implemented).

## 3. Font coverage and kmscon glyph rendering

### Takeaway
On this machine, **Cascadia Code NF covers every relevant range**: half/quadrant blocks (U+2580–259F), braille (U+2800–28FF), sextants (U+1FB00–1FB3B, Symbols for Legacy Computing) and octants (U+1CD00–1CDE5, Unicode 16 Supplement). Unifont covers only the BMP ranges, and Unifont Upper covers sextants and octants. All are in kmscon's font list.

### Cited Findings
- [local test] `fc-list ":charset=<cp>"` checked for U+2580, 2584, 2588, 2596–259F, 2800, 28FF, 1FB00, 1FB3B, 1FB82, 1CD00, 1CDE5:
  - CascadiaCodeNF-Regular.otf: all **Y**
  - unifont.ttf: block/quadrant/braille Y; sextant/octant N
  - unifont_upper.ttf: sextant/octant Y; BMP blocks N
- [local] kmscon 10.1.3 ships `mod-freetype.so`, `mod-psf.so`, `mod-unifont.so` font engines. The config uses `font-engine=freetype` with a comma-separated fallback list, and `kmscon --help` defaults to `--font-engine freetype`.
- Fonts must actually cover block glyphs, or the results break ("Bad font support can ruin …") — [notcurses_visual(3)](https://man.archlinux.org/man/notcurses_visual.3.en); chafa: symbols "only make sense if the output terminal is using a matching font" — [chafa man](https://hpjansson.org/chafa/man/)

### Inferences
- Block glyphs taken from a real font, rather than drawn procedurally the way kitty/foot/wezterm do, can leave hairline gaps or uneven cell edges if the font's glyph does not fill the cell exactly. Cascadia Code is designed with box/block drawing in mind, but this should be checked by eye on kmscon (`chafa --symbols octant` on a gradient test image).
- When the fallback goes to Unifont Upper (8x16 or 16x16 bitmap), cell proportions may differ from Cascadia at large font sizes. Cascadia covers everything, so fallback should not be hit for these ranges.

### Gaps
- I found no documentation on whether kmscon 10.x draws block elements procedurally or from the font. I could not test the visual result on the real console from this agent.

## 4. Bandwidth over SSH and reduction tricks

### Takeaway
Raw truecolor half-block video at 200x60 @ 24 fps is about 10 MB/s. Running it inside a remote tmux brings what crosses SSH down to roughly 1–2 MB/s (measured), and `ssh -C` cuts that by several times more. The main levers are smaller panes, a lower fps (`--vf=fps=12`) and 256 colours.

### Cited Findings
- [local test] raw mpv tct: 404 KB/frame (truecolor), 280 KB (`--vo-tct-256`), 201 KB (`plain`), at 200x60 cells. gzip of 48 frames of truecolor testsrc2: 19.4 MB to 1.4 MB. With 256 colours: 13.4 MB to 0.23 MB (synthetic content compresses unrealistically well). Natural-ish mandelbrot raw: 455 KB/frame, gzip ratio about 6.5x.
- [local test] tmux client stream: 47 KB/frame (testsrc2) and 78 KB/frame (mandelbrot), so 24 fps gives about 1.1–1.9 MB/s uncompressed. gzip reduces it about 5–8x.
- timg offers `TIMG_ALLOW_FRAME_SKIP=1` for slow remote links — [timg README](https://github.com/hzeller/timg)

### Inferences
- Over LAN SSH with tmux, 24 fps half-block video at full pane size should be fine. Over WAN, use `ssh -C`, `--vf=fps=10`, `--vo-tct-256` and a smaller pane.
- `-c full` vs `-c 256` in chafa/ncplayer has a similar effect: a shorter SGR per cell.

### Gaps
- No measurements over a real high-latency link. ssh -C ratios are inferred from gzip, not measured.

## 5. Audio over SSH

### Takeaway
mpv plays audio on the machine where it runs. When you SSH in and play there, the sound comes out of the remote host's speakers.

### Cited Findings
- I found no primary source in this session dedicated to mpv audio over SSH. The statements below are inferences.

### Inferences
- Options: `--no-audio` / `--ao=null` (silent). Accept the remote speakers (fine when the remote is the kmscon machine itself). Or forward PipeWire-Pulse over SSH (for example `ssh -R` to a pulse socket/TCP and set `PULSE_SERVER`), which adds complexity and goes against "few moving parts". ncplayer has no documented audio. timg is video-only.

### Gaps
- No verified source for the PipeWire-over-SSH recipe. If needed, take it from the PipeWire docs.
