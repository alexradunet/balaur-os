# Balaur OS

A minimal operating system for working with a coding agent, and for learning how Linux
works while you do. It is Alpine Linux exactly as Alpine ships it, plus **balaur**: a
small agent written in Rust that you talk to in a line-based chat, in a terminal window
on a machine with a screen, or on the plain console, over SSH and on a headless server.
balaur runs commands for you, explains what it does, and extends itself by writing
small extensions.

It is an early, one-person project. It follows no proven pattern, and it gives an agent
a shell on your machine: read "What to know before you install" first.

## What you get

- Stock Alpine Linux 3.25: its kernel, its installer tools, OpenRC, apk, doas.
- `balaur`, a line-based chat on the console. It speaks one protocol, OpenAI-style Chat
  Completions, so it works with a hosted service or a model server you run yourself
  (llama.cpp, vLLM, Ollama). No provider is built in: the first run asks for a server's
  URL, API key and model, and tests them.
- Rust, cargo and a C compiler on the device, because balaur builds itself there.
- On a machine with a screen, a small graphical session: sway, with balaur in a terminal
  window, so that a login that needs a web page (OAuth, two-factor, a CAPTCHA) can be
  finished in Firefox, which balaur installs when you say yes. Without a screen, the same
  chat runs on the console.

## Install

On a PC or a virtual machine with a wired network, Wi-Fi, or a phone sharing its
connection over USB, boot the Alpine **standard** x86_64 ISO from
[alpinelinux.org/downloads](https://alpinelinux.org/downloads/). Check the download
first against the `.sha256` file published beside it:

    sha256sum -c alpine-standard-*.iso.sha256

Log in as `root` (no password) and type one line:

    setup-alpine -f https://raw.githubusercontent.com/alexradunet/balaur-os/main/install/install.sh

**On Wi-Fi, or sharing a phone's connection over USB?** Run `setup-interfaces` first.
For Wi-Fi, pick `wlan0`: it lists the networks and asks for the password. For a phone,
plug it in and turn on USB tethering, then run `ip link` and check that its interface is
listed (`usb0` or `enx...`; wait a few seconds and run it again if not), and pick that.
Answer `dhcp` for the address. With the network up, the line above skips its own
automatic network step, which picks the first interface it sees, and the installer keeps
what you chose.

It asks which disk to **erase**, a password for the user `balaur`, and a rescue
password for root (keep that one on paper), then installs and tells you to reboot. Then log in as `balaur`: balaur runs since boot, and on the main console and the serial console your login joins it. On a machine with a screen, the login on the main console opens sway with balaur in a window; Super+Shift+E ends it and logs you out. Ctrl+D closes balaur's window, or logs you out on the console, and leaves it running (tty2 gives a plain shell). For a server that never has a screen, start the install with `BALAUR_GUI=0 setup-alpine -f ...` to leave the graphical session out. The first start builds
the agent (about a minute on four cores, with no network: the installer fetched what it
needs) and asks for your model server.

**No network after the reboot?** (A phone's tethering is off again, or Wi-Fi was not set
up.) balaur says so and offers `n`, which runs `doas setup-interfaces -r` to connect, and
`s`, a shell. A plain shell is always on tty2 (Ctrl+Alt+F2, also from sway).

The script is short; read [install/install.sh](install/install.sh) before running it.
It was tried on a 4 GB virtual machine; less memory is untested.

## What to know before you install

- **The agent runs as you.** Anything in your home folder it can read, change or
  delete, your SSH and API keys included, and it can send data anywhere on the network.
- **Root needs your password, every time.** A command that changes the system goes
  through `doas`, which asks you for the password you chose, for that one command.
  The separate root password is only for logging in on the console if the `balaur`
  account ever breaks; never give it to the agent.
- **balaur asks before a command runs** when nothing has allowed it, and shows the whole
  command. A small filter (the permission gate) lets everyday commands through without
  asking. It reads the command's text and can be fooled; it is there to reduce prompts,
  not to protect you.
- **There is no undo for the whole machine.** The previous build of balaur is kept,
  older packages stay in a cache, and `/etc` is under git, but if the system breaks badly, the way back is the
  Alpine USB stick and a reinstall. Keep a copy of what matters in your home folder.
- Nothing is tested on real hardware beyond what
  [SOURCES.md](SOURCES.md) records.

## Develop

Development happens in a QEMU virtual machine driven by one script. On a Debian-like
host it needs `qemu-system-x86`, `qemu-utils`, `ovmf`, `socat`, `jq`, `openssh-client`,
`python3` and access to `/dev/kvm`.

    cp ~/Downloads/alpine-standard-3.25.0-x86_64.iso vm/alpine.iso
    vm/vm.sh install        # in one terminal: serves the installer, prints the line to type
    vm/vm.sh run iso        # in another: boots the ISO; log in as root, type that line
    vm/vm.sh run            # afterwards: boots the installed system
    vm/vm.sh ssh            # a shell in it

`vm/vm.sh` with no arguments lists everything it does. `./check` runs every test and
exits 0 only when all of them pass; Rust is built and tested inside the VM, so run it
there after a change (see [AGENTS.md](AGENTS.md)).

## Read more

- [PLAN.md](PLAN.md): every decision that is in force, and why.
- [ROADMAP.md](ROADMAP.md): what is planned and not built.
- [LEARN.md](LEARN.md): the terms, explained for someone new to operating systems.
- [skills/](skills/): what balaur itself reads before a task.

## Licence

[MIT](LICENSE).
