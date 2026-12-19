# term.everything ecosystem: forks, successors, packaging, community reports (as of 2026-12-19)

Method: GitHub REST API (`gh api` and unauthenticated curl), AUR RPC v5, repology API, Copr API v3, Homebrew and Flathub APIs, nixpkgs raw path, hn.algolia.com API, web search. All queries run on 2026-12-19.

## Is it really "last updated December 2025"? Upstream state

### Takeaway
No. The last *release* is the 0.7.8 pre-release (2025-12-06), but `main` got 8 more commits up to 2026-03-18. Since then there have been no commits, no release, and no maintainer replies on GitHub. The issue tracker is still active, with detailed bug reports as late as 2026-11-14.

### Cited Findings
- Repo metadata: `pushed_at` 2026-03-18T19:19:31Z, 8,137 stars, 200 forks, 17 open issues, not archived, AGPL-3.0 — [GitHub API repos/mmulet/term.everything](https://api.github.com/repos/mmulet/term.everything)
- Releases: 0.7.8 (2025-12-06), 0.7.7 (2025-12-03), 0.7.6 (2025-11-17), 0.7.5 (2025-11-11), 0.5.4 (2025-10-12). 0.7.8 is marked `prerelease=true` (so `/releases/latest` returns 404). Assets: a single static binary for x86_64 (1,172 downloads) and one for ARM (283) — [releases API](https://api.github.com/repos/mmulet/term.everything/releases)
- Commits since the release (9 in total, including the release commit def8c93 of 2025-12-06): on 2026-01-31 and 2026-02-01, mmulet refactored and moved Desktop.go into a `wayland` package, split inputs into InputEvents, documented the wayland package, committed generated files, and updated the dependency list in Contributing.md. On 2026-03-18, PR #44 by blobcoder21 was merged ("add ID_LIKE fallback for distro detection, add more distros", in distribute.sh). No functional fixes landed — [commits API](https://api.github.com/repos/mmulet/term.everything/commits?since=2025-12-06T00:00:00Z)
- The maintainer's last visible activity is a comment on 2026-01-12 in issue #43 (an app is not scaled to `--virtual-monitor-size` over SSH from Windows Terminal), promising a fix "in the next update, which I'm hoping to get done this week/weekend". No such update was released — [issue #43](https://github.com/mmulet/term.everything/issues/43)
- PR #42 (Nimrodium: nix flake, `--verbose`/debug.log, fail fast instead of hanging) has been open since 2026-01-04 and was last updated 2026-07-06. It has not been merged — [PR #42](https://github.com/mmulet/term.everything/pull/42)
- Issues opened in 2026, all with no maintainer reply: #45 "can't display" (2026-05-21), #46 "does this really work??" (Firefox opens outside the terminal; 2026-07-14), #48 no CJK text in Firefox, Chrome or pcmanfm, though it "works well on Ubuntu 26.04.1" (2026-10-19), #49 HN badge (2026-11-06), and #50–#54 by deliriumrock on 2026-11-14 — [issues list](https://github.com/mmulet/term.everything/issues)
- Issues #50–#54 (2026-11-14) describe concrete defects in the current Go code:
  - #50: `Client.MainLoop` busy-loops on a closed connection. With gnome-calculator, CPU sits at 200–240% while the app is idle and 280–290% after it exits. The cause is that `io.EOF` is treated as "no data" in `GetMessageAnd_fileDescriptors.go`.
  - #52: `xdg_popup` is never configured or drawn, so GTK 4 apps freeze when a tooltip or menu opens.
  - #51: in Kitty mode, every frame is a new image that is never deleted, and the picture freezes in zellij.
  - #53: the pointer is offset by one cell.
  - #54: Kitty-mode frames are slow (111 ms versus 8.5 ms) in zellij.
  — [#50](https://github.com/mmulet/term.everything/issues/50), [#52](https://github.com/mmulet/term.everything/issues/52), [#51](https://github.com/mmulet/term.everything/issues/51)
- Upstream branches: `main`, `typescript` (last commit 2025-11-11, "Note about the typescript version"), and `linux_dma_buf_test` (2025-10-26). The branches `update_chafa`, `wit_go_plugin` and `wit_go_version` no longer exist upstream; copies survive in the mirror forks Mu-L and CrazyForks — [branches API](https://api.github.com/repos/mmulet/term.everything/branches), [Mu-L fork branches](https://api.github.com/repos/Mu-L/term.everything/branches)

### Inferences
- The project is dormant, not dead or archived. It has had no code activity for about 9 months and no release for over 12. Open bug reports go unanswered, including a CPU busy-loop and a GTK 4 freeze, both relevant to running Chromium for long sessions.
- "December 2025" is accurate only for releases. A build of `main` would differ from 0.7.8 mainly by refactoring and installer tweaks, not by bug fixes.

### Gaps
- Whether the maintainer is active elsewhere (other repos, social media) was not checked.

## Active forks ahead of upstream

### Takeaway
Of the 200 forks, only two are ahead of upstream `main`, and both are small. Nimrodium (13 commits, the content of open PR #42) adds a Nix flake and better error handling. furrysalamander (2 commits, 2026-07-01) replaces the CGo mmap with pure-Go `unix.Mmap`. No fork carries the fixes for issues #50–#54, and no fork has releases or a following.

### Cited Findings
- Method: listed all 200 forks (two pages of `/forks?sort=newest&per_page=100`). I compared every fork whose `pushed_at` falls after 2025-12-06 and differs from upstream's push timestamps (2026-03-18T19:19:31Z and 2026-02-01T01:55:51Z, which mark pure syncs). — [forks API](https://api.github.com/repos/mmulet/term.everything/forks?sort=newest&per_page=100)
- **Nimrodium/term.everything**: 13 commits ahead, 0 behind, pushed 2026-07-06, 0 stars. Commits from 2026-01-04 and 05:
  - adds `flake.nix` and `flake.lock`
  - switches the default shell to `/bin/sh` for NixOS
  - adds `error.go` and a `--verbose` flag
  - makes `SetVirtualMonitorSize` return errors
  - makes the program "return early if command failed instead of just hanging"
  - a "merged" sync on 2026-07-06

  Files touched: Makefile, distribute.sh, MainLoop.go, ParseArgs.go, SetVirtualMonitorSize.go, help.md — [compare main...Nimrodium:main](https://api.github.com/repos/mmulet/term.everything/compare/main...Nimrodium:term.everything:main)
- **furrysalamander/term.everything**: 2 commits ahead, 0 behind, pushed 2026-07-01, 0 stars. The commits are "Replace CGo mmap with pure Go unix.Mmap" and "Rename module to github.com/furrysalamander/term.everything", which touch many files because of the import-path rename — [compare main...furrysalamander:main](https://api.github.com/repos/mmulet/term.everything/compare/main...furrysalamander:term.everything:main)
- The other recently pushed forks have 0 commits ahead of upstream: MocLG (2026-08-05), woodhead2019 (2026-05-04), KongLimheng (2026-04-06), A-Archives-and-Forks, phpmooc, Mu-L and CrazyForks. jevans3, reynoldsme and zhangshijun55 are behind upstream (73, 8 and 8 commits) and not ahead. reynoldsme has a `disable-terminal-scale` branch; reynoldsme filed several feature requests in 2025 — same compare endpoint per fork
- Gitee mirrors exist (gitee.com/eeya2/term.everything, gitee.com/anydev/term.everything) — [web search result](https://gitee.com/eeya2/term.everything)

### Inferences
- No community fork has taken over maintenance. The fork changes are developer conveniences, not fixes for the open defects.

### Gaps
- Only each fork's default branch was compared against `main`. Non-default branches in forks, apart from the few listed, were not checked.
- Gitee mirrors were not inspected for divergent commits.

## Successors, rewrite history, similar projects

### Takeaway
The "Go rewrite" happened inside upstream: it began as a WIT.COM-sponsored `wit_go_version` branch (issue #17), became `main` with 0.7.x, and left the TypeScript code on a `typescript` branch. There is no rename or successor. Related 2026 projects take a different approach: brow6el (Chromium/CEF rendered as Sixel or Kitty images, packaged in a Fedora Copr) and zenbu-labs/terminal-browser (Chromium via the Kitty protocol).

### Cited Findings
- Issue #17: "WIT.COM Inc has generously offered to sponsor development of a golang version of term.everything! Development will take place on the branch wit_go_version... goal is to reach feature parity with the Typescript version", with later integration into wit.com's Go GUI. The issue was closed 2025-11-11 — [issue #17](https://github.com/mmulet/term.everything/issues/17)
- On HN (2025-12-13/16), mmulet wrote about "porting term.everything from typescript to go", building on Alpine with static musl linking because of CGo C dependencies (chafa) — [HN comment 46250959](https://news.ycombinator.com/item?id=46250959), [HN comment 46283374](https://news.ycombinator.com/item?id=46283374)
- **brow6el**: a "Terminal web browser with Sixel and Kitty graphics support using Chromium (CEF)", with vim-style navigation. Upstream is codeberg.org/janantos/brow6el. Copr `greg-at-redhat/brow6el` ships it for fedora-43 and fedora-44 x86_64 (also EPEL/RHEL 9 and 10), with builds as late as 2026-05-02 (versions 0.3.4-5 and 0.2.9-25). The same Copr also packages yaft-drm, "a DRM/KMS framebuffer terminal emulator with Sixel graphics". It has no fedora-45 chroot — [Copr API project](https://copr.fedorainfracloud.org/api_3/project?ownername=greg-at-redhat&projectname=brow6el), [Copr builds](https://copr.fedorainfracloud.org/api_3/build/list?ownername=greg-at-redhat&projectname=brow6el&limit=5)
- The Register covered brow6el on 2026-01-02 ("Finally - a terminal solution to the browser wars"). I did not read the article itself (paywall redirect) — [The Register](https://www.theregister.com/2026/01/02/brow6el_browser_terminal/)
- Other brow6el packaging: an unofficial AppImage (danrobi11, 2026-01-03) and Debian packages of libcef and brow6el at debian.vejeta.com (vejeta/debian-packages, pushed 2026-11-07) — [GitHub search brow6el](https://github.com/search?q=brow6el&type=repositories)
- **zenbu-labs/terminal-browser**: embeds Chromium in a terminal via the Kitty graphics protocol. Created 2026-07-06, v0.3.2 by 2026-07-30, with Linux support listed on its roadmap (per a web-search summary, not verified on GitHub). A Nix flake (Sammyalhashe/terminal-browser-flake, 2026-11-03) and a Windows port (yeroo/agwinterm-browser) exist — [everydev.ai listing](https://www.everydev.ai/tools/terminal-browser), [sourceforge mirror](https://sourceforge.net/projects/terminal-browser.mirror/)
- **waylandcraft** (EVV1E): a Wayland compositor inside Minecraft, 3,015 stars, pushed 2026-12-06. An issue #46 commenter compared its Firefox behaviour to term.everything's — [GitHub API](https://api.github.com/repos/EVV1E/waylandcraft), [issue #46](https://github.com/mmulet/term.everything/issues/46)

### Inferences
- For "a browser in a terminal pane", brow6el in particular is the actively developed 2026 alternative, and it has a Fedora Copr. It still needs a Sixel or Kitty capable terminal (it recommends foot). The rendering limits of kmscon and tmux are covered by other research notes; this one did not verify them.
- Per project memory, in-terminal browsers were already tried and rejected (2026-12-17). Whether brow6el was among them is unknown here.

### Gaps
- I did not verify on GitHub whether zenbu-labs/terminal-browser runs on Linux.
- I did not search for projects citing term.everything beyond GitHub, HN and web search. GitHub's full-text repo search for "term.everything" was too noisy to use.

## Packaging

### Takeaway
term.everything is barely packaged anywhere. The only distro package is a stale AUR `-bin` at 0.7.5. It is absent from Fedora, Copr, nixpkgs, Homebrew and Flathub. The upstream-endorsed install is the static binary from GitHub releases, plus a `distribute.sh` that detects the distro.

### Cited Findings
- AUR: `term-everything-bin` 0.7.5-1, last modified 2025-11-15, 0 votes, maintainer j-g00da, not flagged out of date (although upstream is at 0.7.8). There are no AUR results for "term.everything" or "termeverything" — [AUR RPC](https://aur.archlinux.org/rpc/v5/search/term-everything?by=name)
- Repology lists only that AUR package (status "unique") — [repology API](https://repology.org/api/v1/project/term-everything)
- Copr: project search for "term.everything", "term-everything" and "termeverything" returns nothing — [Copr API search](https://copr.fedorainfracloud.org/api_3/project/search?query=term-everything)
- nixpkgs: `pkgs/by-name/te/term-everything/package.nix` returns 404, and a GitHub issue/PR search for "term.everything" in NixOS/nixpkgs gives 0 results. The only Nix packaging is the flake in Nimrodium's fork / open PR #42 — [nixpkgs raw path](https://raw.githubusercontent.com/NixOS/nixpkgs/master/pkgs/by-name/te/term-everything/package.nix), [PR #42](https://github.com/mmulet/term.everything/pull/42)
- Homebrew: formula `term-everything` returns 404 (it is a Linux-only program anyway) — [formulae.brew.sh](https://formulae.brew.sh/api/formula/term-everything.json)
- Flathub: search finds no matching app id — [Flathub search API](https://flathub.org/api/v2/search)
- Upstream: the GitHub release binary (`term.everything.mmulet.com-dont_forget_to_chmod_+x_this_file`), statically linked against musl — [releases](https://github.com/mmulet/term.everything/releases), [HN comment](https://news.ycombinator.com/item?id=46250959)

### Inferences
- On Fedora 45, the only route is to drop the upstream binary into `~/.local/bin` or build from source with Go. This goes against the repo rule to "prefer Fedora packages", and nothing would deliver updates (though there are none upstream either).

### Gaps
- Not checked: Debian/Ubuntu PPAs, openSUSE OBS, conda, or Go module proxies.

## Community reports in 2026 (Chromium/Firefox, tmux, bare console, stability/security)

### Takeaway
2026 reports are few and mixed. One user says it "works well" on Ubuntu 26.04.1 with Firefox and Chrome (but no CJK). Others report Firefox escaping to the host display, apps that can't display, and serious CPU and freeze bugs. I found no report of running it inside tmux or on a bare Linux console (kmscon/fbcon) without a host compositor, and no security discussion.

### Cited Findings
- #48 (2026-10-19): "works well on Ubuntu 26.04.1", but CJK characters are not shown in Firefox, Chrome or pcmanfm — [issue #48](https://github.com/mmulet/term.everything/issues/48)
- #46 (2026-07-14): Firefox starts outside the terminal. A reply (2026-11-15) suggests trying "another browser like brave" — [issue #46](https://github.com/mmulet/term.everything/issues/46)
- #45 (2026-05-21): "can't display" (screenshot only) — [issue #45](https://github.com/mmulet/term.everything/issues/45)
- #50 and #52 (2026-11-14): CPU busy-loop of 200–290% and GTK 4 popup freezes (details above) — [#50](https://github.com/mmulet/term.everything/issues/50), [#52](https://github.com/mmulet/term.everything/issues/52)
- #51 and #54 (2026-11-14): Kitty-mode frames never deleted, and slow inside the zellij multiplexer. These are the only multiplexer-related reports; none mention tmux — [#51](https://github.com/mmulet/term.everything/issues/51), [#54](https://github.com/mmulet/term.everything/issues/54)
- An issue search for "tmux", "tty", "kmscon", "framebuffer" and "security" in the repo finds no relevant issues. "chromium" matches only #28 (a 2025 segfault on Debian) — [GitHub issue search](https://github.com/mmulet/term.everything/issues?q=tmux)
- Hacker News (hn.algolia, since 2025-12-06): no 2026 story or comment about term.everything. The 2026 hits are false matches on "term. Everything". The last relevant discussion is mmulet's comments in December 2025. The original Show HN (2025-09-09) had 1,094 points and 144 comments — [HN Algolia](https://hn.algolia.com/api/v1/search?query=term.everything&tags=story), [Show HN](https://news.ycombinator.com/item?id=45181535)
- Web search found no Reddit threads or 2026 blog posts. The coverage it did find is from 2025: Hackaday 2025-09-10, adaltas 2025-09-16, korben.info — [Hackaday](https://hackaday.com/2025/09/10/everything-in-a-linux-terminal), [adaltas](https://www.adaltas.com/en/2025/09/16/term-everything-terminal-gui-apps/)

### Inferences
- Running Chromium for long periods is exposed to #50 (CPU burn after any client disconnect, which Chromium's helper processes and popups may trigger) and #52 (GTK 4 popups). Chromium itself does not use GTK 4 for its UI, so #52 may not apply directly. Its own popups (menus, omnibox dropdowns) do use xdg_popup, so they may not appear at all. This is an inference from the bug descriptions and is untested.
- The combination "tmux pane on a kmscon console with no host compositor" has no known reports, positive or negative. It would be uncharted territory.
- There is no published security review. term.everything is a from-scratch Wayland compositor under active-bug conditions, and Chromium's sandbox is independent of it.

### Gaps
- Reddit was not searched directly (the search tool returned no Reddit results), so threads may exist that I didn't find.
- No first-hand test on Fedora 45 / kmscon was done in this research.
