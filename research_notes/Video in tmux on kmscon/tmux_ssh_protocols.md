# Pixel graphics (sixel, kitty) through tmux and over SSH: video and images

Local facts were checked read-only on the target machine (Fedora 45, 2026-12-17): `tmux -V`, a grep of the tmux binary, `tmux display -p`, `man tmux`, `man mpv`, `mpv --vo=help`, `rpm -q`, `dnf repoquery`.

## Q1. tmux sixel support: is it in Fedora's tmux 3.8? How does tmux handle sixel images?

### Takeaway
Yes. Fedora's tmux-3.8-2.fc45 is built with sixel. The binary contains `sixel_parse`, `tty_cmd_sixelimage` and `screen_write_sixelimage`, and `tmux display -p '#{sixel_support}'` prints `1`. tmux decodes sixel images, stores them per pane and re-sends them to the outer terminal. It keeps at most 20 images across the whole server, crops them on scroll and drops them when text overwrites them. That works for still images. For video, tmux has to parse, store and re-emit every frame, which costs a lot.

### Cited findings
- **Local check:** `tmux -V` reports `tmux 3.8` (package `tmux-3.8-2.fc45.x86_64`). The binary contains `sixel_parse`, `sixel_parse_colour`, `tty_cmd_sixelimage` and `screen_write_sixelimage`, and `tmux display -p '#{sixel_support}'` returns `1`. `man tmux` documents `sixel_support` as "1 if server has support for SIXEL", and the terminal feature `sixel` and capability `Sxl` as "Indicates that the terminal supports SIXEL". (Local check. Fedora's tmux.spec could not be fetched because src.fedoraproject.org returned an Anubis bot block, but the binary settles the question.)
- **Changelog by version:**
  - 3.4: "Add basic support for SIXEL if built with --enable-sixel".
  - 3.5: fixes a crash on an invalid colour register and removes "SIXEL images before reflow".
  - 3.6: "Save and restore images in alternate screen", "Do not mistake other DCS sequences for SIXEL", adds the `sixel_support` format, and preserves transparency and raster attributes.
  - 3.6b: fixes image removal while in the alternate screen.
  - 3.7: "Bump the maximum number of SIXEL images to 20" and fixes the scaled SIXEL size calculation.
  - 3.8 and 3.8a: no image changes.
  - Source: [tmux CHANGES](https://raw.githubusercontent.com/tmux/tmux/master/CHANGES)
- **Kitty graphics on tmux master (unreleased 3.9):** CHANGES under "3.8a TO 3.9" says "tmux can receive and display images using the Kitty graphics protocol (Michael Grant)". It also says "Images now scroll with pane content, are clipped correctly around floating panes and remain visible in copy mode", and "The configure flag is now --enable-images". — [tmux CHANGES](https://raw.githubusercontent.com/tmux/tmux/master/CHANGES)
- **3.9 is not released yet:** the latest release is 3.8a (09 Dec). — [tmux releases](https://github.com/tmux/tmux/releases)
- **How images are stored (tmux 3.8a `image.c`):**
  - Each image is kept in its own screen's `s->images` list, and a global `all_images` queue tracks them all.
  - `MAX_IMAGE_COUNT` is 20 across the whole server, not per pane. When it is reached, the oldest image is freed.
  - Each image records its cell position and size and a text `fallback`, which is used for clients without sixel.
  - On scroll, `image_scroll_up` moves an image up, frees it once fully off-screen, or crops and rescales the sixel data (`sixel_scale`) when it is partly off-screen.
  - `image_check_line` and `image_check_area` free any image that overlapping writes touch.
  - Source: [tmux image.c @3.8a](https://raw.githubusercontent.com/tmux/tmux/3.8a/image.c)
- **Input buffer limit:** large sixel or graphics payloads can be dropped when they exceed tmux's input buffer. In one case tmux logged `input_dcs_dispatch: 1048575 bytes (discard)`, and the maintainer suggested raising `input-buffer-size`. — [tmux discussion #4583](https://github.com/orgs/tmux/discussions/4583). Yazi recommends `set -s input-buffer-size 104857600` to "Avoid tmux dropping images over 1 MiB". — [Yazi image preview docs](https://yazi-rs.github.io/docs/image-preview)
- **Default builds:** sixel is off by default in tmux builds, and Yazi tells users to make sure tmux was built with `--enable-sixel`. — [Yazi docs](https://yazi-rs.github.io/docs/image-preview). Fedora's build is not affected; see the local check above.

### Inferences
- With a sixel-capable outer terminal (foot, WezTerm, xterm, Konsole, and others), still images in a tmux pane work on Fedora today with no rebuild. They stay tied to the pane, survive window switches through the stored copy, and fall back to text placeholders on clients without sixel.
- Sixel video through tmux is possible in principle, because every frame is just a new image. But tmux must decode each frame, store it, free the previous one and re-encode it for the outer terminal. Expect it to be slower and more prone to tearing than sixel without tmux. The 20-image cap and the roughly 1 MiB default input buffer also matter for large frames.
- In tmux 3.9, once released and packaged, the kitty protocol is native and images scroll with their pane. That would make the kitty protocol the cleaner path inside tmux. Fedora will also need to enable the renamed `--enable-images` flag.

### Gaps
- I found no benchmark or bug report measuring sixel video frame rates inside tmux.
- Exactly how tmux re-encodes sixel for each client on redraw was not confirmed. The rendering path is outside `image.c`.
- It is unknown whether Fedora's packaging of 3.9 will pass `--enable-images`.

## Q2. Kitty graphics protocol through tmux (passthrough, Unicode placeholders) and which tools support it

### Takeaway
In tmux 3.8, the kitty protocol works only through `allow-passthrough`. Directly placed images are not tied to a pane, so they do not move on scroll or window switch. Unicode placeholders (`U=1`) fix this: the image is drawn where ordinary placeholder characters sit, and tmux moves those characters like any other text. `kitten icat` turns placeholders on automatically when it passes through tmux. mpv's `--vo=kitty` passthrough does not use placeholders.

### Cited findings
- **Local setting:** `tmux show -g allow-passthrough` returns `on` on this machine. In `man tmux`, `on` passes `\ePtmux;...\e\\` sequences only when the pane is visible, and `all` passes them even when it is invisible. (Local man page.)
- **What placeholders are:** they allow "using images inside any host application that supports Unicode", and "Since this character is just normal text, Unicode aware application will move it around as needed". — [kitty graphics protocol](https://sw.kovidgoyal.net/kitty/graphics-protocol/)
- **`kitten icat`:**
  - `--passthrough` defaults to `detect`, which wraps sequences for tmux automatically, and enabling it "implies `--unicode-placeholder`".
  - `--transfer-mode` takes `file`, `memory` or `stream`. Only `stream` (data sent in escape codes) works remotely, and icat "even works over SSH".
  - Source: [icat docs](https://sw.kovidgoyal.net/kitty/kittens/icat/)
- **chafa:** `--passthrough [auto, none, screen, tmux]`. `auto` "will enable passthrough if the Kitty terminal is detected along with one of the supported multiplexers". Formats are `iterm, kitty, sixels, symbols`. The man page does not mention placeholders or video. — [chafa man page](https://hpjansson.org/chafa/man/)
- **timg:** the README says tmux "filters out the escape codes", but that timg can show high-resolution images in tmux 3.3 or later inside a kitty terminal with `-pk`. — [timg README](https://github.com/hzeller/timg). Release v1.5.1 notes "tmux-in-Kitty support". — [timg v1.5.1](https://github.com/hzeller/timg/releases/tag/v1.5.1)
- **Yazi:** the old kitty protocol "Doesn't work under `tmux`". Yazi's tmux recipe needs `allow-passthrough on`, a larger `input-buffer-size`, and `update-environment TERM TERM_PROGRAM`. — [Yazi docs](https://yazi-rs.github.io/docs/image-preview)
- **An Emacs package (kitty-graphics v0.6.0) playing video with mpv `--vo=kitty`:**
  - It wraps kitty APC sequences in the tmux DCS passthrough envelope.
  - It has a placeholder mode, where "the image lives in the multiplexer's character grid as placeholder cells".
  - Known tmux caveat: "an image can stick to its old spot after scrolling until those cells are overwritten".
  - Source: [cashmere.rs blog](https://cashmere.rs/blog/kitty-graphicsel-v060-video-browser-and-improved-tmux/)
- **mpv:** `--vo-kitty-auto-multiplexer-passthrough=<yes|no>` (default no) will "Automatically detect terminal multiplexer to passthrough escape sequences ... Currently only supports tmux and GNU screen." (Local `man mpv`, mpv 0.41.0.) Neither `man mpv` nor `--list-options` shows a placeholder option for the kitty video output.

### Inferences
- mpv video passed through tmux is drawn at absolute screen positions computed from the pane's size, so splits, zoom and window switches can leave stale frames behind. It works best in a zoomed or single-pane window, with mpv's `--vo-kitty-left/top/cols/rows` options set to the pane geometry if needed.
- For still images inside tmux 3.8, kitty placeholders (`kitten icat`, and tools that implement `U=1`) are the most robust option. Once tmux 3.9 ships with native kitty support, passthrough and placeholders may no longer be needed.

### Gaps
- Not verified: whether chafa 1.18, timg 1.6 or Yazi now emit `U=1` placeholders in tmux. The docs I reached do not say.
- notcurses (`ncplayer`) behaviour in tmux was not researched in depth.

## Q3. mpv `--vo=sixel` and `--vo=kitty`, timg, notcurses: options, performance, SSH

### Takeaway
On this machine, Fedora's mpv 0.41.0 has `--vo=kitty` but not `--vo=sixel`. `mpv --vo=help` lists kitty, tct and caca, so Fedora's build does not link libsixel. For sixel video, use timg (Fedora package `timg-1.6.3`) or a non-Fedora mpv build. mpv's kitty shared-memory mode is fast but local only. Over SSH, every frame travels as base64 escape codes.

### Cited findings
- **Local check:**
  - `mpv --vo=help` lists `kitty`, `tct` and `caca`, and no `sixel`. libsixel is not installed.
  - `dnf repoquery` shows these are available: `chafa-1.18.3`, `timg-1.6.3`, `notcurses-utils-3.0.17` (provides ncplayer) and `libsixel-utils-1.10.5`.
- **mpv kitty output (local `man mpv`):**
  - "Tested with kitty and Konsole. You may need to use --profile=sw-fast to get decent performance."
  - `--vo-kitty-use-shm` (default no) "is much faster than sending the data as escape codes, but is not supported by as many terminals. It also only works on the local machine and not via e.g. SSH connections."
  - Other options: `--vo-kitty-cols/rows/width/height/left/top`, `--vo-kitty-config-clear` (default yes, clears on reconfigure), `--vo-kitty-alt-screen` (default yes) and `--vo-kitty-auto-multiplexer-passthrough`.
- **mpv sixel output (documented in `man mpv` even though Fedora's build lacks it):**
  - "Tested with mlterm and xterm", and the "Sixel image output is not synchronized with other terminal output from mpv, which can lead to broken images. The option --really-quiet can help."
  - `--vo-sixel-buffered` "may work as well", and `--profile=sw-fast` is suggested for performance.
  - Further options: `--vo-sixel-dither`, `--vo-sixel-fixedpalette` (default yes, XTERM256 palette), `--vo-sixel-reqcolors` (default 256, lower is faster), `--vo-sixel-threshold`, `--vo-sixel-config-clear`, `--vo-sixel-alt-screen`, and `--vo-sixel-cols/rows/width/height/left/top/pad-x/pad-y`.
  - "mpv doesn't use the last row with sixel because this seems to result in scrolling".
- **timg:** plays video (`timg some-video.mp4`). Its modes are kitty, iTerm2 and sixel (`-ps`), plus quarter-block (`-pq`) and half-block (`-ph`) text. For remote high-resolution video with bandwidth problems it suggests `TIMG_ALLOW_FRAME_SKIP=1` and raising `--compress`. Block mode is "the only way if your terminal is connected remotely via ssh" (meaning a terminal without pixel graphics). — [timg README](https://github.com/hzeller/timg)
- **Sixel cost per frame:** one developer limited video to the kitty backend because "The Sixel path re-emits every frame, which is far too expensive for video". — [cashmere.rs](https://cashmere.rs/blog/kitty-graphicsel-v060-video-browser-and-improved-tmux/)

### Inferences
- The realistic local setup is `mpv --vo=kitty --vo-kitty-use-shm=yes --profile=sw-fast` in a kitty-protocol terminal. Over SSH, drop `use-shm`, and use `--vo-kitty-auto-multiplexer-passthrough=yes` inside tmux.
- For a single command that works with both sixel (foot) and kitty terminals, `timg` covers both, and its frame skipping and `--compress` are built for remote use.

### Gaps
- I found no published fps measurements for mpv kitty or sixel output, either locally or over SSH.
- Not verified: whether mpv's kitty output sends RGB uncompressed or zlib-compressed (`o=z`) in stream mode. Bandwidth depends heavily on this.

## Q4. Over SSH: bandwidth per frame and whether compression helps

### Takeaway
Over SSH only in-band transfer works: kitty with `t=d`, sixel, or text blocks. Pixel video at a useful size needs tens to hundreds of Mbit/s unless it is compressed or scaled down. Text half-blocks need far less bandwidth, but give terminal-cell resolution.

### Cited findings
- **Kitty transfer modes:** the modes are direct (`t=d`), file (`f`), temp file (`t`) and shared memory (`s`). "Remote clients, those that are unable to use the filesystem/shared memory to transmit data, must send the pixel data directly using escape codes."
- **Kitty encoding:** data is base64 in chunks of 4096 bytes or less. Formats are `f=24` RGB, `f=32` RGBA (the default) and `f=100` PNG. "only RFC 1950 ZLIB based deflate compression is supported ... o=z".
- Source for both points: [kitty graphics protocol](https://sw.kovidgoyal.net/kitty/graphics-protocol/)
- **mpv:** shared memory "only works on the local machine and not via e.g. SSH connections". (Local `man mpv`.)
- **icat:** use `--transfer-mode=stream` remotely. — [icat docs](https://sw.kovidgoyal.net/kitty/kittens/icat/)

### Inferences
These are my own arithmetic, not from sources:
- **Raw RGB:** a 640x360 frame is 691,200 bytes, or about 922 KB after base64 (×4/3). At 24 fps that is about 22 MB/s, roughly 177 Mbit/s. At 320x180 it is a quarter of that, about 44 Mbit/s.
- **zlib (`o=z`) or PNG:** these cut the size, but how much depends on the content. Natural video compresses poorly with deflate, perhaps 1.5 to 3 times smaller (estimate).
- **Sixel:** paletted (256 colours) and run-length coded, so it is often smaller than base64 RGB per frame. It is expensive to encode and decode, and quality is limited by dithering.
- **Text half-blocks:** each cell carries about 2 pixels with 24-bit SGR codes. That is about 40 bytes per cell, so a 200x50 pane costs about 400 KB per frame unoptimised. Encoders send only the cells that changed.
- **`ssh -C`:** zlib in SSH helps uncompressed base64 RGB and the repetitive SGR text, which compress well. It helps little with PNG or `o=z` payloads that are already compressed, and it costs CPU on both ends.
- **Practical outcome:** on a LAN, kitty stream mode at a reduced resolution, around 320–640 px wide, is plausible. Over WAN, block text (timg `-ph/-pq`, mpv `--vo=tct`) or heavy downscaling with frame skipping is the realistic choice.

### Gaps
- I found no measured bandwidth or fps figures for sixel or kitty video over SSH. The numbers above are back-of-envelope.

## Q5. Overall verdict: the best protocol for video in a tmux pane, also over SSH

### Takeaway
- **Today (tmux 3.8, Fedora mpv without sixel):** with a kitty, ghostty or WezTerm outer terminal, use `mpv --vo=kitty --vo-kitty-auto-multiplexer-passthrough=yes` in a zoomed or single pane. Locally, add `--vo-kitty-use-shm=yes`. Over SSH, use stream mode with a reduced resolution.
- **Foot (sixel only):** tmux handles sixel natively and keeps it tied to the pane. Use `timg -ps`, since Fedora's mpv lacks `--vo=sixel`. Expect a lower frame rate.
- **tmux 3.9:** once it ships with `--enable-images`, native kitty support with images that scroll with their pane makes kitty the clear winner.
- **Fallback for any terminal:** `mpv --vo=tct` or `timg -ph/-pq` text blocks work in any terminal, including kmscon, and over any SSH link.

### Cited findings
- Fedora tmux has sixel compiled in, and Fedora mpv has no sixel output (local checks above).
- mpv offers kitty multiplexer passthrough for tmux and screen, and its shared memory mode is local only (local `man mpv`).
- tmux master adds native kitty graphics, with images that scroll with pane content. — [tmux CHANGES](https://raw.githubusercontent.com/tmux/tmux/master/CHANGES)
- Sixel re-emits every full frame, which is costly for video. — [cashmere.rs](https://cashmere.rs/blog/kitty-graphicsel-v060-video-browser-and-improved-tmux/)

### Inferences
- The outer terminal decides everything. kmscon itself has no sixel or kitty support, which the AGENTS.md notes already reflect. Pixel video in a tmux pane therefore needs a different outer terminal (foot, kitty and so on) attached to tmux, possibly over SSH. On kmscon, only text-block video (`--vo=tct`, timg `-ph`) is possible.
- Pareto: `mpv --vo=tct` (already installed) works everywhere today with no new packages. Pixel video is the 20% extra that depends on the client terminal.

### Gaps
- There is no empirical fps comparison between sixel and kitty inside tmux.
- The release date of tmux 3.9 and its arrival in Fedora are unknown.
