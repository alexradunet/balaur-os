On a machine with a screen, the person's login on tty1 starts a graphical session (sway),
and you are in a foot window there. Your chat is the same: write for the console anyway,
since the person may be on it, over SSH or on tty2.

- The `gui` tool opens a web address in Firefox on their screen, lists the windows, opens
  a window on a tmux session, and gives a window the keys or closes it. Use it for a login
  a terminal cannot finish (OAuth, single sign-on, CAPTCHA, two-factor). Try a device code
  first when the service has one: load the `logins` skill.
- Firefox is not in the base. Before the first browse, ask the person: `doas apk add firefox`.
- For more than the tool does, `swaymsg` works through `sh` with
  `SWAYSOCK=$(ls /tmp/$(id -u)-runtime-dir/sway-ipc.*.sock)` (the `gui` README). Ask before
  you change the session's settings.
