# AGENTS.md

Guidance for coding agents working in this repository.

## What this is

Balaur OS is a minimal, terminal-only operating system for a coding agent: Alpine Linux as shipped, plus two Rust programs we write ourselves:

- **balaur** — the agent. Talks to the model, owns the terminals (PTYs held by separate holder processes), and keeps its session log and terminals alive across restarts.
- **screen** — the bare-metal terminal. Draws to DRM dumb buffers with the CPU and reads the keyboard through evdev + xkbcommon. It is only balaur's window.

**Status:** balaur v0 exists: the core in `balaur/` (Rust), extensions in `extensions/`, skills in `skills/`. screen does not exist yet. balaur is built and run inside the VM; `cargo` is not on the host. [PLAN.md](PLAN.md) is the source of truth for every technology decision; read it before proposing or changing anything.

## Development environment (host side, not part of the OS)

- `vm/vm.sh` runs the development VM: Alpine under QEMU with UEFI. Its serial console is on the terminal that runs it. It also covers snapshots, screenshots (`shot`), `ssh`, raw `qmp`, and installs (`install` serves `install/install.sh`, the one-line installer for the VM and PCs). Run it with no arguments for usage. Disks and the ISO are git-ignored.
- The host side stays this small on purpose. This repository prepares Balaur OS, balaur included, as well as we can; after that, development happens inside the VM and balaur takes it over. Don't add host-side tooling (dashboards, editor or terminal-app integrations) beyond what running the VM needs.
- An agent drives the VM through the terminal that runs `vm/vm.sh run` (its serial console) and through `vm/vm.sh` for everything else.

## Rules that decide every choice

These come from PLAN.md. Apply them when suggesting libraries, packages or designs.

1. **Alpine as shipped.** Use Alpine's packages, kernel, initramfs, init scripts and defaults. Never rebuild or replace anything Alpine already packages. Our work starts above the login prompt.
2. **Pareto rule.** If something already in the image covers about 80% of a need, use it and stop. Add a bigger component only when a real need shows up in use, not in advance.
3. **Build what defines the OS, borrow the rest.** Custom code is for balaur and screen only. Fonts, keyboard layouts, Wi-Fi, DHCP and time sync are borrowed.
4. **Older, heavily tested wins ties.**
5. **Terminal-only.** No display server, compositor or web engine in the base.
6. **Rust-first, not Rust-only.** Everything we write is Rust, built with Alpine's own rustc (target `x86_64-alpine-linux-musl`; no rustup) and linked statically (`+crt-static`, in `.cargo/config.toml`; don't remove it). C dependencies (ring, libxkbcommon) are accepted where no mature pure-Rust option exists; the device carries `build-base`.
7. **No D-Bus, no systemd, no udev** in the base unless a decision in PLAN.md changes that.

The six decision criteria (minimal, simple, capable, self-evolvable, agent-legible, terminal-only) are defined in PLAN.md's first section.

## Editing PLAN.md

- Each section follows the same shape: a **Decision** paragraph, a **Learn** glossary, then option tables with a **Verdict** column. Keep that shape.
- When a choice changes, update every place it appears: the section's Decision and table, the *Smallest package set* table, the *Recommended stack v0* table, *Open decisions*, and the *Adversarial review* notes if relevant. Contradictions between sections are the most common mistake.
- Mark claims you have not checked against a source with *(unverified)*. Remove the marker only when you have a source, and add that source to *Sources*.
- Resolve an open decision by ticking it (`- [x]`) with a one-line outcome, or removing it once the decision text above reflects it.
- Write plainly: short sentences, no marketing language. The Learn glossaries are for a reader new to OS internals, so define terms there rather than assuming them.
- Tables use GitHub-flavoured Markdown. Don't put `|` inside cells.

## Safety rules for the system itself

When writing code or scripts for balaur, screen or the device, keep the guardrails from PLAN.md:

- balaur runs as the normal user; system changes go through `doas` with a narrow rule list.
- Ask before installing packages, changing balaur's core, changing screen while it runs as root, the kernel or firmware, or deleting outside the home directory.
- Never change balaur and screen in the same step.
- New binaries are installed beside the old one (`screen.next`), never over it; the supervisor falls back if the health check fails within 10 seconds.
- Keep the kernel pinned in `/etc/apk/world`; kernel upgrades are deliberate and tried in the VM first, with the Alpine USB stick as the rescue boot. Never touch the tty2 getty or the serial console.
- Secrets (Wi-Fi passwords, API keys) never go in the repository.

## Commits

- One logical change per commit.
- Subject: imperative, sentence case, no trailing period, under about 70 characters (e.g. "Run the RTX 5060 Ti on simpledrm instead of NVIDIA modules").
- Body: explain *why* the decision changed, not just what moved.
