# gui

## What

The graphical session, and the agent's hands in it. On a machine with a screen, the
person's login on tty1 starts sway, a Wayland compositor, with balaur in a foot window.
On a machine without one, nothing changes: the login runs balaur on the console.

- **`./session`** is what `/etc/profile.d/balaur.sh` runs at the login on tty1. It starts
  sway only when there is a display device (`/dev/dri/card*`), sway and foot are
  installed, the user is in the group `seat`, and `~/.config/balaur/gui-off` does not
  exist. It sets what sway needs on Alpine without logind or D-Bus: `XDG_RUNTIME_DIR`
  (`/tmp/<uid>-runtime-dir`, the user's alone), `LIBSEAT_BACKEND=seatd`,
  `WLR_RENDERER=pixman` (sway draws with the CPU, which works on simpledrm) and
  `DBUS_SESSION_BUS_ADDRESS=disabled:`. sway's output goes to `sway.log` in that folder.
  When sway fails, or ends within 10 seconds, it says so, shows the end of the log, and
  exits 1: the login then runs balaur on the console. When the person ends sway
  (Super+Shift+E), it exits 0 and the login ends.
- **`./sway.conf`** is sway's config when the person has no `~/.config/sway/config`:
  Alpine's `/etc/sway/config`, then `exec foot -e balaur`. In foot, a bare `balaur` joins
  the head balaur in tmux, as on the console: Ctrl+D closes the window and leaves balaur
  running. Super+Shift+Enter opens it again; Super+Enter opens a shell.
- **The `gui` tool** (`./run`) finds sway's socket from outside the session (the head
  starts at boot, before sway) and asks sway, through `swaymsg`, to:
  `windows` (id, program, title), `browse` a `https://` or `http://` address in Firefox,
  `terminal` (a foot window attached to a tmux session), `focus` and `close` a window.
  Programs are started by sway (`swaymsg exec`), so they belong to the session. Only
  fixed words, numbers and checked names reach sway's `exec`: an address is handed to
  `./browser` in a file.
- **Firefox** runs with its own profile, in the runtime folder: logins stay while sway
  runs and are deleted when it ends (and when the next session starts). Without D-Bus a
  running Firefox cannot be handed a new address, so `browse` closes it first: its pages
  go, its logins stay. Firefox is not installed with the system; the tool says so.

From a shell, outside the session, `swaymsg` needs the socket:

    export SWAYSOCK=$(ls /tmp/$(id -u)-runtime-dir/sway-ipc.*.sock)
    swaymsg -t get_tree | jq '.. | objects | select(.pid?) | {id, app_id, name}'

To leave sway for the rescue login: Ctrl+Alt+F2. Back: Alt+F1.

Not tried yet (ROADMAP.md): a key plugged in after sway started, a passkey, a whole login
with two-factor and CAPTCHA, the PC with the RTX 5060 Ti.

## Test

    ./check

With stand-ins for sway, swaymsg, foot, firefox and `id -nG`, it checks when the session
starts and when it does not, the settings and config sway gets, the log and the profile's
removal; and each action of the tool, including that an address with `$( )`, quotes and
`;` reaches Firefox as written and never reaches sway. It needs tmux, whose server's
socket stands in for sway's.

## Needs

- Packages, from Alpine's `community` repository: `sway`, `foot`, `seatd`,
  `libudev-zero` (it replaces `eudev-libs`, so that libinput finds the keyboard and the
  mouse without a udev daemon), `font-dejavu`. `firefox` only for `browse`.
- `seatd` in the default runlevel, and the user in the group `seat`.
- The tty1 branch of `/etc/profile.d/balaur.sh`, which runs `./session`.
- `jq` and tmux (in the base).

The installer sets up all of these unless it was run with `BALAUR_GUI=0`.

## Remove

1. Per person: `touch ~/.config/balaur/gui-off`. The next login on tty1 runs balaur on
   the console.
2. For everyone: delete the folder from `extensions/` in the repository and run
   `doas balaur-ship`. `/etc/profile.d/balaur.sh` finds no `session` and runs balaur on
   the console.
3. The system's part, each step through doas: `rc-update del seatd default`,
   `delgroup balaur seat`, `apk del sway foot seatd font-dejavu firefox`, and
   `apk add eudev-libs` before `apk del libudev-zero` if another package still needs a
   libudev. Then `etckeeper commit`.
