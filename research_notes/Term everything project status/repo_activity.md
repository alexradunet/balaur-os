# term.everything (mmulet/term.everything): repository maintenance activity as of 2026-12-19

All data below was pulled from the GitHub REST/GraphQL API (authenticated `gh api`) on 2026-12-19. URLs cite the
matching API endpoint or the github.com page. "Verified" = read from the API. "Inference" = my reading of it.

## Is December 2025 really the last update? Commits on every branch

### Takeaway
No. The last *release* is 0.7.8 (2025-12-06), but `main` has 8 commits after it, the last on **2026-03-18**
(a merged community PR). Since 2026-03-18 there are no commits on any branch: about 9 months with no code.

### Cited Findings
- Repo `pushed_at` = 2026-03-18T19:19:31Z; `updated_at` = 2026-12-18T21:26:19Z (updated_at moves with stars, so it does not mean code changed) — [API repo](https://api.github.com/repos/mmulet/term.everything)
- Branches: `main` (head c8e04be), `linux_dma_buf_test` (head 4687933, 2025-10-26 "actually get fourcc and modifiers without faking"), `typescript` (head 724696d, 2025-11-11 "Note about the typescript version") — [API branches](https://api.github.com/repos/mmulet/term.everything/branches)
- Commits on `main` after the 0.7.8 release commit (def8c93, 2025-12-06T01:46Z "Beta version 0.7.8"), oldest first — [API commits](https://api.github.com/repos/mmulet/term.everything/commits?sha=main):
  - 2026-01-31 d21dc5a (mmulet) Update dependencies in Contributing.md
  - 2026-01-31 d9dc3f3 (mmulet) refactor a little and move Desktop.go from termeverything to wayland
  - 2026-01-31 c971883 (mmulet) Merge branch 'main'
  - 2026-01-31 aa9bb28 (mmulet) refactor inputs into new InputEvents file
  - 2026-02-01 170f569 (mmulet) added doc for the wayland package
  - 2026-02-01 554ea94 (mmulet) commit generated files so that the wayland...
  - 2026-03-15 7b3141c (blobcoder21) fix: add ID_LIKE fallback for distro detection, add more distros
  - 2026-03-18 c8e04be (mmulet) Merge pull request #44 from blobcoder21/improve-distro-detection
- The two side branches have had no commits since 2025-10-26 and 2025-11-11 — [API commits linux_dma_buf_test](https://api.github.com/repos/mmulet/term.everything/commits?sha=linux_dma_buf_test); [API commits typescript](https://api.github.com/repos/mmulet/term.everything/commits?sha=typescript)

### Inferences
- The 2026 maintainer commits (Jan 31 to Feb 1) are a refactor (pulling the Wayland code into its own package) and docs, not user-facing fixes. The March commit is a contributor's distro-detection fix that mmulet merged. None of it was released, so anyone running the release binary is still on 0.7.8.
- "Last update December 2025" is right for releases and wrong for the repo: the last code change was March 2026.

### Gaps
- I did not diff the 2026 commits, so I cannot say if they change runtime behaviour beyond what the messages say.

## Tags and releases after 0.7.8

### Takeaway
There are none. 0.7.8 (2025-12-06T01:49:49Z, prerelease) is the newest tag and the newest release. Every release so far is marked prerelease ("beta").

### Cited Findings
- Tags: 0.7.8, 0.7.7, 0.7.6, 0.7.5, 0.5.4, 0.5.3, 0.5.1, 0.5.0 — [API tags](https://api.github.com/repos/mmulet/term.everything/tags)
- Releases (all prerelease=true, draft=false): 0.7.8 2025-12-06, 0.7.7 2025-12-03, 0.7.6 2025-11-17, 0.7.5 2025-11-11, 0.5.4 2025-10-12, 0.5.3 2025-09-18, 0.5.1 2025-09-09, 0.5.0 2025-09-09 — [API releases](https://api.github.com/repos/mmulet/term.everything/releases)
- README still says "Download the beta test now!" and links the releases page — [README](https://github.com/mmulet/term.everything)

### Inferences
- Releases came every few weeks from Sept to Dec 2025 (8 in 3 months), then stopped.

### Gaps
- Draft releases are visible only to people with push access. An authenticated non-member saw none.

## Issues and PRs, and the maintainer's last activity

### Takeaway
There are 45 issues/PRs: 16 open issues, 20 closed issues, 1 open PR, 8 closed PRs. Users still file issues (the last on 2026-11-14), but nothing has been closed since 2026-03-18. mmulet's last activity in the repo is a comment on 2026-07-06, where he says he has been "incredibly busy" for 6 months and doesn't know when he'll have time.

### Cited Findings
- Counts (issues API, state=all): 16 open issues, 20 closed issues, 1 open PR, 8 closed PRs. `open_issues_count` = 17 — [API issues](https://api.github.com/repos/mmulet/term.everything/issues?state=all)
- Newest issues: #50–#54 on 2026-11-14 by one user (deliriumrock): 100% CPU busy-loop on a closed client connection, Kitty-mode frames never deleted (picture freezes in zellij), xdg_popup never configured (GTK 4 apps freeze when a menu or tooltip opens), pointer offset by one cell, slow uncompressed Kitty frames. Also #49 (2026-11-06), #48 (2026-10-19, "looks not support i18n UI") and #46 (2026-07-14, "does this really work??"). None has a maintainer reply — [issue #52](https://github.com/mmulet/term.everything/issues/52); [issue #50](https://github.com/mmulet/term.everything/issues/50)
- Last issue/PR closed: PR #44, merged 2026-03-18. Before that, issue #40, closed 2025-12-06 — [PR #44](https://github.com/mmulet/term.everything/pull/44)
- mmulet's comments since 0.7.8 — [API issue comments](https://api.github.com/repos/mmulet/term.everything/issues/comments):
  - 2026-01-05, PR #42: "I can review this in about a week from now."
  - 2026-01-12, issue #43 (evince stuck in top-left and not scaling to --virtual-monitor-size over ssh): "I'll implement it in the next update, which I'm hoping to get done this week/weekend." That update never shipped.
  - 2026-01-12, PR #42: "Pushing it back another week."
  - 2026-03-18, PR #44: "Thanks!" (on merging it)
  - **2026-07-06, PR #42 (latest maintainer activity in the repo):** "I haven't looked at it yet because the last 6 months have been incredibly busy and this got pushed to the side. So, very sorry for ghosting you on this... Realistically, I don't know when I'll have time to look at this." — [PR #42](https://github.com/mmulet/term.everything/pull/42)
- PR #42 (Nimrodium: debug.log feature and a nix flake), opened 2026-01-04, is still open. Last comment from the author on 2026-07-06 — [PR #42](https://github.com/mmulet/term.everything/pull/42)
- Latest comment of any kind: 2026-11-15, on #46, by a user (55teal) — [issue #46](https://github.com/mmulet/term.everything/issues/46)
- The repo events feed for the last ~90 days has only stars (WatchEvent) and forks, the latest on 2026-12-18 — [API repo events](https://api.github.com/repos/mmulet/term.everything/events)

### Inferences
- The maintainer's own words, in his latest message, describe a project on indefinite hiatus. Reports since then, including real bugs such as the CPU busy-loop and the GTK 4 popup freeze, have had no reply.
- Issue numbers 24, 25, 36, 38, 39, 41 and 47 are missing from the issues list. Discussions share the same numbering (#25, #36, #38, #41 are discussions). #47 returns 404, so it was likely deleted or transferred.

### Gaps
- The API cannot show an issue that was deleted, so #47's content is unknown.

## Maintainer statements on project status (README, pinned issues, discussions, archive)

### Takeaway
There is no formal status notice: the repo is not archived, nothing is pinned, the README has no maintenance note, and there is no "looking for maintainers" post. The only status statement is the 2026-07-06 comment on PR #42.

### Cited Findings
- `archived: false`. Not renamed: the API serves it at mmulet/term.everything with no redirect — [API repo](https://api.github.com/repos/mmulet/term.everything)
- No pinned issues. Discussions: 6 in total. The latest is mmulet's "Beta 0.7.8" release announcement (#41, 2025-12-06). None is newer — [GraphQL repository.discussions/pinnedIssues](https://github.com/mmulet/term.everything/discussions)
- README: no line matches maintain/status/hiatus/archive. It still points to the beta download and to the TypeScript version branch — [README](https://github.com/mmulet/term.everything)

### Inferences
- The project is dormant but not abandoned in any formal sense. It could pick up again, but nothing points to a date.

### Gaps
- Only the newest 5 discussions were listed (total 6). The one not shown is older than 2025-09-22.

## The maintainer's GitHub activity elsewhere in 2026

### Takeaway
mmulet's public GitHub activity in 2026 is small, and the latest dated push is April 2026. The public events feed (last 90 days) is **empty**, so there were no public events from roughly late September to 2026-12-19.

### Cited Findings
- `users/mmulet/events/public` returned 0 events — [API user events](https://api.github.com/users/mmulet/events/public)
- Repos by last push: mmulet/emergent-misalignment (a fork) 2026-04-19; term.everything 2026-03-18; mmulet/pupapppupps 2026-03-11; mmulet/mmulet.com 2026-01-12; then forks of chafa (2025-12-29) and inspect_evals (2025-12-24), and find_divergence_tokens (2025-12-17) — [API user repos](https://api.github.com/users/mmulet/repos?sort=pushed)
- Profile `updated_at` 2026-12-11 (a profile edit, not a code push). Bio: "Creator of Term.Everything, Fontemon, Code Relay, and JellyML." 42 public repos — [API user](https://api.github.com/users/mmulet)

### Inferences
- The forks of AI-evaluation repos (inspect_evals, emergent-misalignment, bergson) suggest his time has gone to ML/AI-safety work, which fits his "incredibly busy" comment. This is speculative.
- Private activity (private repos, other hosts) does not show here, so "no public events" is not "no activity".

### Gaps
- The events API keeps only 90 days, so activity from April to September 2026 can't be listed event by event, beyond the pushed_at dates above.

## Is the repo archived? Stars and forks

### Takeaway
It is not archived. It has 8,137 stars and 200 forks, and people still star it every few days (several in December 2026).

### Cited Findings
- archived=false, stargazers_count=8137, forks_count=200, created 2025-09-07, has_discussions=true, description "Run any GUI app in the terminal❗" — [API repo](https://api.github.com/repos/mmulet/term.everything)
- WatchEvents on 2026-12-18 (2), 12-14, 12-10 (2), 12-09 (2), 12-07 (2), 12-06; ForkEvent on 2026-12-03 — [API repo events](https://api.github.com/repos/mmulet/term.everything/events)

### Inferences
- People are still interested in the project, but the maintainer isn't working on it. Fixes for the open bugs would likely have to come from a fork. I did not check whether any of the 200 forks is ahead of upstream.

### Gaps
- I did not check whether any fork is active or ahead of upstream (e.g. Nimrodium's branch for PR #42).
