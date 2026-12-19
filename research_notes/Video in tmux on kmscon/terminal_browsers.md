# Full web browsers inside a terminal (kmscon / tmux / SSH), as of Dec 2026

Context: kmscon-10.1.3-3.fc45 (truecolor, no sixel/kitty graphics), tmux 3.8, Fedora 45.
Local checks (read-only, 2026-12-17): `cage-0.3.1` is already installed. Fedora repos carry `chromium 159.0.8154.58`, `firefox 162.0`, `foot 1.28.0`, `kitty 0.48.2`, `chafa 1.18.3`, `w3m 0.5.3`, `lynx 2.9.3`, `elinks 0.20.0`, `links 2.30`. **Not in Fedora:** carbonyl, carboxyl, browsh, awrit, term.everything, chawan, ghostty. nodejs/npm, podman and docker are not installed. The tmux binary contains "sixel" strings (5 matches) and the `allow-passthrough` option, so it was probably built with sixel support. I didn't test this.

## Carbonyl (Chromium → terminal blocks): status, install, behaviour

### Takeaway
Carbonyl is the only tool here that puts real Chromium, including video, into plain truecolor text cells, so it would work in kmscon, tmux and SSH. It is abandoned, though. The last commit was Feb 2023 and it pins **Chromium 111.0.5511.1**, about 48 major versions behind Fedora's Chromium 159. Using it for general browsing is a serious security risk. No maintained Chromium-based fork exists. The active fork, Carboxyl, has switched to Servo and has no media/video.

### Cited Findings
- Latest release v0.0.3, 2023-02-18. Last commit 2023-02-26, last push 2024-07-01. 91 open issues, about 19.6k stars — GitHub API [repos/fathyb/carbonyl](https://github.com/fathyb/carbonyl), [releases](https://github.com/fathyb/carbonyl/releases)
- `chromium/.gclient` pins `chromium/src.git@111.0.5511.1` — [carbonyl/chromium/.gclient](https://github.com/fathyb/carbonyl/blob/main/chromium/.gclient)
- Chrome 111 shipped in March 2023 and has had no updates since — [ghacks](https://www.ghacks.net/?p=189404). A review notes that a Chromium fork must be kept up to date to stay secure — summarized via [WebSearch results / Linux Magazine 2023](https://www.linux-magazine.com/Issues/2023/272/Light-Browsing)
- v0.0.3 changelog adds "Enable h.264 support" and "Introduce quadrant rendering". v0.0.2 adds "Better true color detection", resize handling and a navigation UI — [changelog.md](https://github.com/fathyb/carbonyl/blob/main/changelog.md)
- README: "runs at 60 FPS, and idles at 0% CPU usage", "starts in less than a second", uses about 50x less CPU than Browsh. It does not need a window server ("works in a safe-mode console") and "even runs through SSH". The only known issue listed is "Fullscreen mode not supported yet". The Linux build without Docker needs the same dependencies as Chromium — [README](https://github.com/fathyb/carbonyl)
- Install options: `docker run --rm -ti fathyb/carbonyl https://youtube.com`, `npm install --global carbonyl`, or prebuilt Linux amd64/arm64 binaries — [README](https://github.com/fathyb/carbonyl). The npm `latest` tag is `0.0.2-next.bacf3db`, last modified 2023-02-26 — [npm registry](https://registry.npmjs.org/carbonyl)
- Open issues: "Mouse unsupported" (#57, 2023), "Mouse not work in Putty" (#140), "Input while in SSH terminal" (#124), "junk text in terminal after exit if moving mouse" (#169), and "is this project alive? i just want to click on the hyperlinks but i cant" (#202, 2025). A 2026-04 comment on #202: "not hyper active. Last modified 3 years ago… let me know if/when there is an active fork" — [issue #57](https://github.com/fathyb/carbonyl/issues/57), [#124](https://github.com/fathyb/carbonyl/issues/124), [#202](https://github.com/fathyb/carbonyl/issues/202)
- No upstream issue mentions tmux specifically. A GitHub issue search for "tmux" returned only #8 and PR #219 — [issue search](https://github.com/fathyb/carbonyl/issues?q=tmux)
- Forks: about 8 forks pushed in Jul–Nov 2026 (e.g. lucas-campagna/carbonyl-vim, sgrannis1, yayuuu). All have 0–1 stars, and none presents itself as a maintained successor — GitHub API forks list of [fathyb/carbonyl](https://github.com/fathyb/carbonyl/forks)
- **Carboxyl** (carboxyl-rs/carboxyl): "community fork of Carbonyl, now rebuilt around Servo instead of a patched Chromium runtime". v0.2.0 released 2026-10-23, last push 2026-12-16, 186 stars. It is built with `cargo build`. It needs no window server and runs over SSH, at 60 FPS by default. Text is drawn as real terminal glyphs from Servo's accessibility tree; image, gradient and canvas cells are drawn as pixels using "Kitty, Sixel or iTerm2 graphics when the terminal has them, and quadrant blocks when it does not" (`--graphics auto|kitty|sixel|quadrant`). It includes the JS JIT, WebCrypto and WebGL. "Desktop clipboard, WebGPU, WebXR, and GStreamer media are not enabled in the default terminal build" — [carboxyl README](https://github.com/carboxyl-rs/carboxyl). There is also an AUR `carboxyl-servo-git` package — [AUR](https://aur.archlinux.org/packages/carboxyl-servo-git)

### Inferences
- On kmscon in tmux, Carbonyl should render: it needs only truecolor plus the ▄/quadrant block glyphs, and tmux passes those through once `terminal-features ',*:RGB'` is set. Mouse is unreliable per the issues, and keyboard input over SSH has reported problems.
- Chromium 111 with an h.264-enabled media stack, three-plus years unpatched, should not be used on the open web, including YouTube's ad/JS surface. At most use it for trusted or local sites.
- Carboxyl is maintained and uses Fedora-agnostic Rust, but Servo has weaker site compatibility than Chromium and video is off. It does not meet "Chromium-class incl. video". Its text-as-glyphs mode would look better on kmscon than Carbonyl's all-pixel output.

### Gaps
- No measured fps for Carbonyl on kmscon or over SSH. The 60 FPS claim comes from the author on a local terminal emulator.
- I didn't verify whether the Carbonyl Docker image or npm binaries still run on Fedora 45 glibc/kernel (likely, but untested).
- I didn't verify whether kmscon's font renders the quadrant glyphs (U+2596–259F). Half-block U+2584 is near-universal.

## Browsh (headless Firefox → text/half-blocks)

### Takeaway
Browsh is alive again: commits landed in Nov–Dec 2026, but the last tagged release is still v1.8.3 (Jan 2024). It drives the system Firefox, which Fedora packages (162.0) and keeps patched, so it is the most security-sane full-engine option on a text-only truecolor terminal. It renders with half-blocks plus real text, can play video (crudely), and works in tmux and over SSH. It is slow and CPU-heavy compared with Carbonyl, and it is not in Fedora.

### Cited Findings
- Last release v1.8.3 on 2024-01-29. Recent commits: 2026-12-10 "fix(webext): open scheme-qualified URLs…", 2026-12-08 "repair release workflow and Homebrew tap automation", 2026-11-02 "add NetBSD release targets". 239 open issues, about 19.2k stars — GitHub API [browsh-org/browsh](https://github.com/browsh-org/browsh)
- Open PR/issue #577 (2026-12-16): "Add mouse and Linux console support, fix startup, exit and form issues". #572 (2026-11) asks "Is there gpm support?" — [browsh issues](https://github.com/browsh-org/browsh/issues/577)
- Browsh starts Firefox headless and connects via an automation protocol. The TTY client uses "▄" half-blocks for two colours per cell, takes mouse input where the terminal supports it, and updates in real time "so you can watch videos". An HTTP service mode serves simplified HTML — [brow.sh docs](https://www.brow.sh/docs/introduction/)
- Browsh enforces a Firefox version check (`ensureFirefoxVersion`). Open issues ask to skip it (#508, PR #513), and #562 reports that it doesn't detect flatpak Firefox — [firefox.go](https://github.com/browsh-org/browsh/blob/master/interfacer/src/browsh/firefox.go), [#508](https://github.com/browsh-org/browsh/issues/508)
- The Carbonyl README claims Carbonyl uses about 50x less CPU than Browsh — [Carbonyl README](https://github.com/fathyb/carbonyl)
- Easier security story: "just update Firefox" — [Linux Magazine 2023](https://www.linux-magazine.com/Issues/2023/272/Light-Browsing)

### Inferences
- With Fedora `firefox` plus the browsh static Go binary from GitHub releases, it should work in a tmux pane on kmscon and over SSH. The docs recommend mosh. Video will be low-res and low-fps.
- The pending "Linux console support" PR (#577) suggests that raw-console use had problems. kmscon is a terminal emulator, so it is probably less affected than the fbcon VT.

### Gaps
- Not verified that Browsh v1.8.3 accepts Firefox 162 (the version check and webext API changes might break it).
- No fps figures found.

## awrit and other graphics-protocol browsers (kitty/sixel)

### Takeaway
awrit (Chromium/Electron via the kitty graphics protocol) is the best "real Chromium, sharp pixels, in a terminal" option, but only in **kitty**. The original is archived (2026-04-25). The active fork, Creator54/awrit v2.4.0 (2026-12-11), is maintained but a one-person project with 11 stars. It cannot work on kmscon, and kitty graphics inside tmux is problematic.

### Cited Findings
- chase/awrit is "A full graphical web browser for Kitty terminal with mouse and keyboard support". It was archived 2026-04-25, with the owner recommending "a more actively maintained fork". It "works best in Kitty v0.31 or newer". Its last native release was awrit-native-rs-2.0.3 (2025-08-25) — [chase/awrit](https://github.com/chase/awrit)
- Creator54/awrit is the most active fork: v2.4.0 on 2026-12-11, v2.3.0 on 2026-11-21. Requirements are "Linux or macOS" plus "Kitty". Features include tabs, vim navigation, OSC 52 clipboard, synchronized output (mode 2026), shared-memory dirty-rect rendering, "Remote browser over SSH, experimental (`awrit show URL --host HOST`)" and AI-agent tooling. Install is `curl … install.sh | sh` or Nix — [Creator54/awrit README](https://github.com/Creator54/awrit)
- term.everything says images run at full resolution in "kitty or iTerm2" (see the next section) — [README](https://github.com/mmulet/term.everything)
- Chawan is a text browser with QuickJS JS (opt-in), CSS colours/flow/table/flex layout, and images via Sixel or Kitty (opt-in; PNG/JPEG/GIF/WebP/SVG). The site lists v0.5.4. Fedora is not among the listed packages (Alpine, Arch, Debian, FreeBSD, Gentoo, Guix, Homebrew, NetBSD, NixOS, Slackware, Void). Video is not mentioned — [chawan.net](https://chawan.net/)
- Carboxyl uses sixel/kitty for detail cells when available — [carboxyl README](https://github.com/carboxyl-rs/carboxyl)

### Inferences
- In a sixel-capable terminal (foot 1.28 in Fedora) plus tmux (which probably has sixel compiled in, unverified), the browser candidates are Carboxyl (sixel mode) or term.everything running Chromium (but chafa-sixel, and its README only names kitty/iTerm2 for full resolution). No Chromium browser targets sixel natively.
- In kitty (0.48.2 in Fedora), awrit (fork) gives the best fidelity, but awrit plus tmux would need `allow-passthrough` and probably still fails. Treat it as "kitty window, not tmux pane".
- Chawan, w3m and lynx are not Chromium-class: no full JS, no video. Chawan is a good lightweight document browser, but it's not packaged for Fedora.

### Gaps
- No source confirms awrit working inside tmux. I didn't check whether Fedora's tmux 3.8 build has sixel enabled at runtime (only the binary strings).
- I didn't verify chawan's latest release date.

## term.everything and other "any GUI app in a terminal" projects

### Takeaway
term.everything (mmulet, Go, 8.1k stars) is a from-scratch Wayland compositor that outputs to the terminal through **chafa**. On a plain truecolor terminal it draws with symbols, so it should work on kmscon, in tmux and over SSH. It can host Firefox, or Chromium in Wayland mode, giving a *current, Fedora-patched* browser with video in a pane. It is beta: last release 0.7.8 (2025-12-06), last push 2026-03-18. The author warns that many apps may crash.

### Cited Findings
- "Run any GUI app in the terminal". Linux-only. "Works on both x11 and Wayland host systems". A demo shows a browser game over SSH, and Firefox at full resolution over SSH in iTerm2. Quality is "limited to the number of rows and columns in your terminal". Shrinking the font raises quality but "performance may go down". There is a demo of watching the *Wing It!* movie. Status is beta at roadmap stage "Term some things": some or most apps may fail or crash — [README](https://github.com/mmulet/term.everything)
- Output is "utf8 characters with ansi escape codes via the chafa library", with keyboard and mouse input from the terminal — [HowIDidIt.md](https://github.com/mmulet/term.everything/blob/main/resources/HowIDidIt.md)
- Releases 0.7.6 (2025-11-17) through 0.7.8 (2025-12-06). The release is a single self-contained binary of about 7.3 MB (x86_64). Usage: `./term.everything… firefox`. `--support-old-apps` adds support for older apps, and `--xwayland "<opts>"` runs Xwayland for X11 apps if it's on PATH (no rootless X) — [releases](https://github.com/mmulet/term.everything/releases), [help.md](https://github.com/mmulet/term.everything/blob/main/termeverything/resources/help.md)
- Fedora packages `chafa 1.18.3`, `chromium 159`, `firefox 162` (local `dnf info`). term.everything itself is not packaged.

### Inferences
- This is the closest match to "Chromium in a tmux pane over SSH" using Fedora-patched browsers: `term.everything -- chromium --ozone-platform=wayland` (or firefox). Image quality on kmscon is chafa-symbol level, which is roughly comparable to or better than Carbonyl's quadrants, since chafa uses a wider symbol set. Text will be unreadable at normal font sizes unless the page is zoomed.
- The "host system x11/Wayland" wording suggests it was tested inside desktops. Running from a kmscon console with no host compositor should work in principle (it *is* the compositor) but is unverified.

### Gaps
- Not verified on a bare console or kmscon, or with Chromium specifically (the README shows Firefox).
- No fps numbers. The project has had no commits since 2026-03, so maintenance is uncertain.
- I found no other 2025–2026 projects of this kind with comparable traction. My search didn't surface any, and "tuifeed" turned up nothing relevant.

## Fallback: kmscon-launch-gui + cage + chromium (not in a terminal)

### Takeaway
cage 0.3.1 is already installed. Running `cage -- chromium` from kmscon gives full-quality, hardware-accelerated Chromium 159 with video. It takes over the whole screen (not a tmux pane) and doesn't work over SSH. It is the fallback when fidelity matters.

### Cited Findings
- Local `rpm -q cage` gives cage-0.3.1-2.fc45. `dnf info chromium` gives 159.0.8154.58 (not installed).

### Inferences
- It meets "Pareto" for actual video watching, while the terminal options cover "glance at a JS-heavy page inside tmux/SSH".

### Gaps
- kmscon-launch-gui behaviour not researched here (other researcher's scope).

## Comparison summary (for report writer)

| Option | Engine (version) | Text-only truecolor (kmscon) | Needs sixel/kitty for good quality | tmux | SSH | Video | Fedora pkg | Maintenance / security |
|---|---|---|---|---|---|---|---|---|
| Carbonyl | Chromium 111 (2023) | Yes (half/quadrant blocks) | No | Yes (expected) | Yes (README); input bugs | Yes (h.264) | No (npm/docker/binary) | Dead since 2023. **Unpatched Chromium** |
| Carboxyl | Servo 0.7 | Yes (glyphs + quadrants) | Better with sixel/kitty | Yes (expected) | Yes | **No** (GStreamer off) | No (cargo) | Active, Dec 2026 |
| Browsh | System Firefox (162) | Yes (half-blocks + text) | No | Yes | Yes (mosh rec.) | Yes, crude | No (Go binary) | Commits Dec 2026, last release 2024. Engine patched by Fedora |
| term.everything + chromium/firefox | System Chromium 159 / Firefox 162 | Yes (chafa symbols) | Full-res only with kitty/iTerm2 | Expected | Yes (demoed) | Yes (demoed) | No (7 MB binary); chafa, chromium in Fedora | Beta, last release Dec 2025. Engine patched by Fedora |
| awrit (Creator54 fork) | Chromium via Electron | No | Kitty only | Unlikely | Experimental remote mode | Yes | No | Fork active Dec 2026, tiny community |
| chawan / w3m / lynx | Own engines | Text yes; images need sixel/kitty | Yes for images | Yes | Yes | No | w3m/lynx yes, chawan no | Fine, but not Chromium-class |
| cage + chromium | Chromium 159 | n/a (full-screen GUI) | n/a | No | No | Yes, full quality | Yes (cage installed) | Best |

Best on current kmscon: **Browsh** (patched Firefox) or **term.everything + Fedora chromium/firefox** for real-engine-with-video in a pane. Carbonyl works best technically but is unsafe. Best with a graphics terminal: **kitty + awrit fork** (sharpest Chromium, but not in tmux), or **foot (sixel) + Carboxyl** if Servo compatibility and no video are acceptable.
