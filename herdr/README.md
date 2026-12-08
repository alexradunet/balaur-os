# Herdr cockpit

A layout and a mod for the Herdr desktop app: a strip under the terminals for building Balaur OS
in its VM. This is host-side tooling for development. None of it goes into the OS image.

- `layouts/balaur-os.json`: the blocks the layout adds under Herdr's `main`, here the `dash`
  (84 px). On install, `__WORKSPACE__` is replaced with the repository's path.
- `mods/balaur-cockpit/`: the cockpit. `probe.sh` reads the state; every action calls
  `vm/vm.sh`, so the cockpit, a person in a shell and an agent all use the same tool.

## Install

```sh
scripts/herdr.sh install    # copy the mod, build the layout, run herdr-app check
scripts/herdr.sh status     # are the installed copies up to date?
```

Herdr gets a copy of the mod, because it does not reload a mod through a symlink. Run install
again after editing anything here; the running app reloads the mod at once.

## Showing it only in this project

herdr-router (`~/Projects/herdr-router`) does this. It switches to the layout named after the
focused terminal's project folder, so a terminal anywhere under `balaur-os/` gets
`balaur-os.json`, and terminals elsewhere get their own layout or stock Herdr. Install
herdr-router first. Without it, install builds a plain layout, and you pick it with
`Ctrl+Shift+L`.

## What it shows

- **VM**: the power button, then four lamps.
  - The power button says BOOT when the VM is off and opens `vm/vm.sh run` in a split beside
    the focused pane. That split is the serial console. `vm/vm.sh run` labels the terminal it runs
    in `balaur.vm=console`, which is how the cockpit finds it, wherever it is moved and however
    QEMU was started there. After QEMU exits, BOOT unlabels that leftover shell (it may be in
    use) and opens a fresh console. When the VM is running, the button says
    STOP: a click presses the ACPI power button (a clean shutdown), and a right-click pulls the
    plug.
  - QEMU: QEMU answers on its QMP socket. A click shows the console, giving it a pane again if
    it has none.
  - SSH: the guest's sshd answers on `localhost:2222`. The lamp checks for the `SSH-` banner,
    because QEMU accepts connections on the forwarded port even before the guest is up.
  - ISO: `vm/alpine.iso` is attached.
  - DISK: how much `vm/balaur.qcow2` really holds. Below 64 MB, nothing has been installed.
- **Snapshots**: how many there are, and the latest one. SNAP saves the running VM (disk,
  memory and devices). SHOT opens a window with the VM's display, taken with QMP `screendump`.
  It has Refresh and Live, which refreshes every 1.5 s. You need the display once screen draws
  to DRM, because nothing it draws reaches the serial console.
- **Plan**: PLAN.md's open decisions, the branch, and uncommitted changes. A click opens PLAN.md
  as Markdown in a pane beside the terminal.

The command palette lists every action under "Balaur OS". No keys are bound.

## Driving the VM from an agent

The console is an ordinary herdr-core terminal with the label `balaur.vm=console`
(`hc get <t> --json`). Then use `hc read`, `hc send`, `hc keys` and `hc wait --output "login:"`.
Everything else goes through `vm/vm.sh` (`snap`, `restore`, `shot`, `ssh`, `qmp`).
