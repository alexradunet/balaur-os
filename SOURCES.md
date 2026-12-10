# Balaur OS — sources

Where the claims in [PLAN.md](PLAN.md) and [ROADMAP.md](ROADMAP.md) come from, newest
first. An *(unverified)* marker in those files is removed only when its source is listed
here. "Development VM" means the claim was tried on the installed system, not only read.

## balaur at login, and Mistral's stream, Dec 10, 2026

- Development VM, a balaur session on `zai-glm-latest` asked to hide the thinking and render markdown: 44 `sh` calls to a working, tested commit. 12 went to reading (all of PLAN.md, long ranges of six source files), and 12 to editing: three hand-written diffs for `patch` were malformed, and `agent.rs` was finally rebuilt from `sed` line ranges. The result was 573 lines, a markdown renderer with tables and links and a new settings file, more than the lean version
- Development VM, the same task again on a fresh install with `edit` and `core-changes` (`zai-glm-latest`): 35 calls to a tested, rebuilt commit of 210 lines (run 1: 44 calls, 573 lines). It loaded `core-changes`, gave a lean plan with a `Cut:` list before asking, and made 10 `edit` calls; 9 worked at once, and one failed because the tool did not expand `~/`, now fixed. It then wrote its first extension, `thinking`, in 11 more calls
- Development VM, the same run: plugging in its first extension with `mv ~/.balaur/extensions.off/thinking ~/.balaur/extensions/` renamed the folder to `extensions`, since that folder did not exist yet; and git said `Author identity unknown` in `~/balaur-os` and `~/.balaur`, where the model copied a name and email from earlier commits. With a throwaway `HOME`, `mkdir -p ~/.balaur/extensions` before the `mv` put the folder at `extensions/demo`, and `git config --global user.name` and `user.email` let the commit through
- Development VM (BusyBox, jq 1.8): `extensions/edit/check` gives 11 of 11 (one place, several lines, shell and regex characters as plain text, deleting, no final newline, UTF-8, missing text, text there twice, empty old text, a file that is not UTF-8, mode kept and line reported); `extensions/permission-gate/test` gives 95 of 95, the six new `edit` cases included. Not yet tried: a balaur session calling the tool

- Development VM (Alpine 3.25.0, BusyBox ash): the new `/etc/profile.d/balaur.sh`, with fake `id`, `tty` and `balaur` on the PATH, started balaur in place of the shell for the user on `/dev/tty1` and `/dev/ttyS0`; printed the hint and went on to a shell on `/dev/tty2` and `/dev/pts/0`; and printed nothing for root and inside tmux. Then, installed with `doas`, a login as `balaur` on the serial console printed the message and started balaur with the resumed session
- Development VM, with `https://api.mistral.ai/v1`: the first turn answered, and every later turn got 422 `extra_forbidden` at `messages[2].assistant.index`. The stored reply had a top-level `"index":0`, which only a field inside the stream's `delta` can put there. After balaur dropped `index` from the delta (a new test; 32 tests pass) and the field was removed from the session log, later turns answered
- The serial console of a VM booted with `vm/vm.sh run iso` boots the live ISO again after the installer's reboot (`BdsDxe: loading Boot0002 "UEFI QEMU DVD-ROM"`); `vm/vm.sh run` boots the installed disk

## Adversarial review and its fixes, Dec 9, 2026

- Development VM (Alpine 3.25.0, rust 1.100.1): before the fix, `doas true` started by the `sh` tool sat stopped (process state T) and no password prompt appeared; after it, the prompt appears and an empty password gives "Authentication failed". Ctrl+C on `sleep 100` stops the command and balaur keeps running. With `yes` running, balaur's memory stayed at 2.6 MB. A key typed before the approval question no longer answers it. A hook returning `updatedInput` with "allow" leads to a question that shows the new command
- Development VM: 31 unit tests pass with `cargo test --release --locked`; `extensions/permission-gate/test` gives the same 88 answers under Alpine's BusyBox 1.38.0 as under dash on the host
- Development VM: a crate under a folder with its own `.cargo/config.toml` builds `--offline` with `serde_json` in 5.7 s and is `static-pie linked`; a second crate sharing the `target-dir` builds in 0.2 s
- Development VM: `/etc/apk/repositories` on a fresh install had `http://dl-cdn.alpinelinux.org/alpine/v3.25/main`; the EFI partition is mounted at `/boot/efi`
- A throwaway VM (4 vCPUs, 4 GB), Dec 9, 2026, installed from the working tree with the one line: 105 s to "Done"; 8 s from power-on to a login. On the installed disk: `/bin`, `/sbin` and `/lib` are links into `/usr`; the mirror line is https; `/etc/apk/cache` links to `/var/cache/apk`, which held only the index after the install and kept `tree-2.3.2-r0.*.apk` after `doas apk add tree`; `/usr/local/share/balaur` belongs to root and `touch` on the gate there is refused; `/etc/doas.d/20-wheel.conf` is `permit :wheel` and two doas calls in a row each asked for the password; the first `balaur` built in 67 s and asked for the base URL; `balaur --rebuild` after a source change took 6 s and left `balaur.prev`; the gate's table gave 88 of 88
- A second throwaway install, Dec 9, 2026, after the decisions on root, `/etc` and terminals: the installer's own password prompt refused an empty password, a 3-character one and two that differed (BusyBox `passwd`, run by root, had accepted an empty one with only "Bad password: too short"); root then logged in on the serial console with the rescue password. `/etc/.git` is mode 700 and reached the disk; its log showed "Balaur OS as installed" and a commit after every apk run, including `doas apk add tree`. Through balaur's `sh` tool, `tmux new-session -d` left a session that later calls found, `send-keys` with `tmux wait-for -S` and then `tmux wait-for` plus `capture-pane -p` returned the command's output, and `kill-session` ended it
- A throwaway install, Dec 9, 2026, for terminals. BusyBox's applets near a multiplexer are `openvt`, `chvt`, `deallocvt`, `nohup`, `setsid` and `microcom`; there is no `script` and no multiplexer, and `/dev/vcs*` is readable only by root and the `tty` group. In Alpine 3.25 main: tmux 3.8-r0 (1021 KB installed; libevent, ncurses; ISC), screen 5.0.3-r0 (609 KB; ncurses, PAM; GPL-3.0-or-later), dtach 0.9-r7 (17 KB; detaches only). With screen installed: `screen -dmS`, `-X stuff` and `-X hardcopy <file>` started a session, typed into it and dumped its screen to a file; nothing was found to wait for a command or report an exit status. With tmux: `wait-for`; `remain-on-exit` with `#{pane_dead_status}` gave a program's exit status (3); a `pane-died` hook with `run-shell` wrote "job ended with status 3"; `source-file -q` with a glob loaded each extension's `tmux.conf` and a `tmux.off.conf` removed the option, the hook and the key again; a file with an invalid option made `source-file` exit 1 while the server still started, and `tmux -f /dev/null` ignored it; `pipe-pane` logged a pane; `tmux -C attach` answered between `%begin` and `%end`; `monitor-silence` with `silence-action any` fired `alert-silence` for a program waiting at a prompt, and `#{window_activity}` gave the time of its last output
- Development VM: Alpine 3.25 main carries etckeeper 1.18.23-r1 (with `lib/apk/commit_hooks.d/etckeeper`) and tmux 3.8-r0
- alpine-conf `setup-user.in` (writes `permit persist :wheel` to `/etc/doas.d/20-wheel.conf`), `setup-alpine.in`, `setup-disk.in` (`BOOTSTRAP_USR_MERGED`), `setup-devd.in`: https://github.com/alpinelinux/alpine-conf (master branch, read Dec 8, 2026)
- doas.conf(5), `persist`: https://man.openbsd.org/doas.conf.5 ; OpenDoas `readpassphrase.c` and `timestamp.c`: https://github.com/Duncaen/OpenDoas
- Alpine 3.25.0 release (Dec 3, 2026; `grub-install` after a GRUB upgrade): https://alpinelinux.org/posts/alpine-3.25.0-released/ ; support dates: https://alpinelinux.org/releases/
- Alpine /usr merge announcement (Oct 1, 2025): https://alpinelinux.org/posts/2025-10-01-usr-merge/
- Alpine openssh password-authentication advisory (Nov 5, 2026): https://alpinelinux.org/posts/2026-11-05-openssh-password-authentication-bypass/
- apk-world(5), apk-cache(5), apk-audit(8): https://github.com/alpinelinux/apk-tools/tree/master/doc
- OpenRC `supervise-daemon` guide (respawn, health checks) and user services guide: https://github.com/OpenRC/openrc ; Alpine 3.25 packages openrc 0.64.3 with `openrc-user`: https://pkgs.alpinelinux.org/packages?name=openrc*&branch=v3.25
- Alpine `rust` APKBUILD (the Alpine target links dynamically by default): https://github.com/alpinelinux/aports/blob/master/main/rust/APKBUILD ; `bubblewrap` 0.13.1 in main, not setuid: https://github.com/alpinelinux/aports/blob/master/main/bubblewrap/APKBUILD
- ureq 3.6.0: default features `rustls` (aws-lc-rs, bundled webpki roots) and `gzip`: https://docs.rs/crate/ureq/3.6.0/features ; root certificates: https://docs.rs/ureq/3.6.0/ureq/tls/enum.RootCerts.html ; aws-lc-rs needs only a C compiler on Linux: https://aws.github.io/aws-lc-rs/requirements/linux.html
- Claude Code hooks, permissions and sandboxing docs ("isn't a security boundary around the program"; a timed-out hook does not block): https://code.claude.com/docs/en/hooks , https://code.claude.com/docs/en/permissions , https://code.claude.com/docs/en/sandboxing
- cargo script is not stable: https://github.com/rust-lang/cargo/pull/16569 ; cargo configuration is read from the current folder and its parents: https://doc.rust-lang.org/cargo/reference/config.html
- Agents that write their own tools: Armin Ronacher, "Pi" (Jan 31, 2026): https://lucumr.pocoo.org/2026/1/31/pi/ ; Anthropic, "Writing tools for agents": https://www.anthropic.com/engineering/writing-tools-for-agents
- kmscon as a distribution's console: https://fedoraproject.org/wiki/Changes/UseKmsconVTConsole ; its README ("loadkeys doesn't work"): https://github.com/kmscon/kmscon ; kmscon, foot and cage in Alpine: https://pkgs.alpinelinux.org/packages?name=kmscon&branch=edge
- Dan McKinley, "Choose Boring Technology": https://mcfunley.com/choose-boring-technology
- Not reached: the Alpine wiki and gitlab.alpinelinux.org answered 403 during the review, so statements that rest on them are marked *(unverified)* where they appear
- The full review, with every finding and its line reference, is kept outside the repository (`reports/`)

## Earlier

- NVIDIA open kernel modules README (595.84); Alpine wiki: NVIDIA and Btrfs
- mini-swe-agent repository; pi coding agent write-up (Mario Zechner)
- ioctl_kd(2) man page; kmscon repository
- libghostty-vt crate docs; ureq crate docs
- herdr-core repository
- Alpine wiki: Device Manager and Configure Networking
- libghostty-vt kitty graphics API and Ghostty 1.4 release notes
- Kitty graphics support by terminal library
- drm-rs and Smithay dumb-buffer example
- HarfRust and rustybuzz deprecation
- yaft-drm, opalterm
- Claude Code setup, openai/codex
- Alpine 3.25 `setup-alpine` (`-c`, `-f` with a URL), `setup-disk` (`ERASE_DISKS`) and `initramfs-init` (`apkovl`), read on the installed development VM
- Deep research on easy Alpine installs, Dec 8, 2026: alpine-conf `setup-alpine.in`, `setup-disk.in` (`ERASE_DISKS`, `lbu package`, world on the target), `setup-user.in`; mkinitfs `initramfs-init.in` (apkovl, tiny-cloud); Alpine wiki "Using an answerfile with setup-alpine"; ncopa's tiny-cloud install example on alpine-devel
- Development VM, Dec 8, 2026: a full install with the one line, then a boot from disk; on the live ISO, BusyBox `wget` fetched an HTTPS page through `ssl_client`
- A throwaway VM (4 vCPUs, 4 GB), Dec 8, 2026: the one-line install with the source clone took 141 s including the reboot; on the installed disk the first `balaur` downloaded its crates and built in 66 s, then printed the provider setup; the second start was instant
- Deep research on minimal extensible agent harnesses, Dec 8, 2026: pi extensions docs (0.73.1 and 1.x), DeepSeek Harness (github.com/deepseek-ai/deepseek-harness), mini-swe-agent, Claude Code hooks and plugins reference, Codex hooks, MCP 2026-07-28 stdio transport. Refuted there: that mini-swe-agent's core is about 100 lines with bash as its only tool
- Mistral docs, Dec 8, 2026: the chat completions endpoint (tools, `finish_reason` values, thinking chunks, arguments sent whole, `data: [DONE]`), the variations balaur's stream parser accepts
- balaur against a fake Chat Completions server in the VM, Dec 8, 2026: request shape, a profile's `extra` fields, no `authorization` header without a key, `reasoning_content` sent back with its message, tool results, and resuming a session. Fault injection on the same server: SSE comments, usage chunks, a mid-stream error, `[DONE]` without a finish, an unknown finish, calls without `index`, a signature and `reasoning_details` sent back, thinking chunks, `retry-after` as a fraction, a date, milliseconds and 3600 s, a quota 429, a repeated 500, stalls before and during a reply, a context-full 400, and switching to a strict server and to one that wants `reasoning_content` on every turn
- Deep research on a vendor-agnostic model layer, Dec 8, 2026: DeepSeek's thinking-mode guide (api-docs.deepseek.com/guides/thinking_mode, `reasoning_content` must go back during tool calls), Gemini thought signatures, ureq 3.6 `config.rs` (no timeouts by default), openai-python's retry rules, llama.cpp server README (pings while reading a prompt, default port 9931). Report kept outside the repository
- Development VM: linux-lts has `CONFIG_FB=y`, `CONFIG_FB_EFI=y`, `CONFIG_DRM_FBDEV_EMULATION=y`
- Adversarial review of the repository, Dec 8, 2026 (alpine-conf, mdev-conf and the kernel config read from the Alpine 3.25 ISO)
- Development VM: `/proc/sys/kernel/sysrq` is 1 and linux-lts has `CONFIG_MAGIC_SYSRQ_DEFAULT_ENABLE=0x1`
- Development VM: `/boot` holds unversioned `vmlinuz-lts` and `initramfs-lts`; `apk add --simulate linux-lts=7.3.7-r1` accepts the pin; Alpine 3.25 packages only the `linux-lts` and `linux-virt` kernels
- Development VM on Alpine 3.25 linux-lts 7.3.7: with bochs blacklisted, `/sys/class/drm/card0` is `simple-framebuffer`; `/etc/mdev.conf` loads modules with `modprobe -q -b`
- Alpine 3.25 rust 1.100.1 on the development VM: host target `x86_64-alpine-linux-musl`, dynamic by default, `static-pie linked` with `+crt-static` (test builds); `apk search` lists `libxkbcommon-static`
