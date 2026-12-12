description: How to get the person logged in to a service that wants a browser (OAuth, single sign-on, two-factor, CAPTCHA): a device code first, then Firefox in the graphical session. Load it when a command asks the person to log in on a web page.

# Logins that want a browser

Many command-line programs log in through a web page. A terminal cannot show one, so
there are two ways, in this order. Nothing here types or reads a password for the person:
they type it, on a page they see.

What was tried is marked. The rest is how these flows are documented to work, not run
on Balaur OS yet.

## 1. A device code (no browser on this machine)

A program that offers a "device" login prints a short code and an address, and waits.
The person opens the address on any device (their phone), types the code, and logs in
there; the program then gets its token. This is OAuth's device authorization grant
(RFC 8628). Look for it in the program's help before anything else: `--help` or its manual
often names a flag such as `--device`, `--use-device-code` or `--web` *(not tried)*.

- Run the program in a tmux session, since it waits (the `terminals` skill), and read
  the code and the address from its screen with `tmux capture-pane -p`.
- Give the person both, on lines of their own, and say what the login is for.
- Wait for the program to end (`tmux wait-for`, as the skill shows), then check the login
  with the program's own status command.

It does not cover everything: some services offer it for few permissions, an employer
may switch it off, and a site that wants a cookie, a CAPTCHA or a passkey has none.

## 2. Firefox in the graphical session

When the machine has a screen and the person is logged in on tty1, the `gui` tool opens a
page on their screen (the `gui` extension's README says how the session works).

1. `gui` with `{"action": "windows"}`: it fails when no session runs. Then there is no
   browser here: give the person the address, to open on another device.
2. Firefox is not in the base. If the tool says it is not installed, ask the person, then
   `doas apk add firefox` (about 265 MiB; their password approves it).
3. `{"action": "browse", "url": "https://..."}` opens the address. Tried in the
   development VM: a web page drew, and a second address closed the open Firefox and
   opened it again with the new one.
4. Tell the person what to do on the page. They type; you wait for the program that
   asked for the login, as above.

A program that opens a browser by itself (`xdg-open`) finds none in the session: give it
the address through `browse` instead *(not tried)*.

Logins made in this Firefox last until sway ends: its profile is deleted then.
