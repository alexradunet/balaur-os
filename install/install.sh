#!/bin/sh
# Balaur OS installer. Runs on Alpine's stock live ISO, as root, and installs onto the whole
# internal disk using only Alpine's own setup-* tools (Alpine as shipped: no custom ISO).
#
# At the live ISO's login prompt, log in as root (no password) and type one line:
#   VM:  setup-alpine -f http://10.0.2.2:8099/install.sh     (vm/vm.sh install serves it)
#   PC:  setup-alpine -f <URL of this file>                   (the README gives the URL)
# setup-alpine brings the network up, downloads this file and runs it as an answer file
# (answer files are shell scripts). This script does the whole install and exits, so
# setup-alpine's own questions never come. Once the network is up, `sh install.sh` works too.
# setup-alpine -f brings the network up by itself only when it is not up yet, by picking the
# first interface with a link (`setup-interfaces -ar`). For Wi-Fi, or a phone's USB tethering
# (its interface can appear late and lose to another one), run `setup-interfaces` first and
# pick the interface (the README says how): the installer keeps the network it finds set up.
#
# It asks three things: which disk to erase (Enter accepts the one it found), a password for
# the user balaur, and a rescue password for root. Everything that can fail (network, packages, balaur's source) happens
# before the disk is touched: the erase is the last step.
#
# Result: hostname balaur, DHCP, BusyBox ntpd, the CDN mirror over https (main and community),
# bash git rust cargo build-base jq tmux etckeeper docs mandoc-apropos, the graphical session's
# sway foot seatd libudev-zero font-dejavu (and iw wpa_supplicant on a machine with
# Wi-Fi), one admin user balaur (wheel; doas asks for the password every
# time), root with the rescue password (console only) or locked, /etc under git (etckeeper),
# balaur's source in ~balaur/balaur-os and its crates in ~balaur/.cargo, its extensions and skills in
# /usr/local/share/balaur (root's copy: see install/balaur-ship), a `balaur` command
# that builds the agent the first time it runs (install/balaur), and /etc/profile.d/balaur.sh,
# which starts balaur in tmux at the balaur user's login on tty1 and the serial console, in a
# sway session on tty1 when the machine has a screen (extensions/gui).
#
# Settings, from the environment: BALAUR_DISK (/dev/...), BALAUR_TZ (Europe/Bucharest),
# BALAUR_KEYMAP ("us us"; default: the kernel's), BALAUR_SSH_KEY (installs openssh with that
# key; password logins are off either way), BALAUR_YES=1 (erase the disk found without
# asking), BALAUR_REBOOT=1, BALAUR_SOURCE (the git repository to clone; default the public
# one), BALAUR_REF (a tag or branch of it; default its main branch), BALAUR_GUI=0 (leave the
# graphical session's packages out: a server that never has a screen).

# vm/vm.sh install fills in the VM's public key here when it serves this file.
BALAUR_SSH_KEY="${BALAUR_SSH_KEY:-}"
BALAUR_SOURCE="${BALAUR_SOURCE:-https://github.com/alexradunet/balaur-os}"

b_say() { printf '\n==> %s\n' "$*"; }
b_die() { printf 'balaur-install: %s\n' "$*" >&2; exit 1; }

# Candidate disks, the way setup-disk judges them: a real device, not optical, not empty,
# not part of RAID/LVM/crypt, nothing on it mounted. The USB stick we booted from is mounted,
# so it never shows up here.
b_candidates() {
	for d in /sys/block/*; do
		n=${d##*/}
		[ -e "$d/device" ] || continue
		[ "$(cat "$d/device/type" 2>/dev/null)" = 5 ] && continue
		[ "$(cat "$d/size")" -gt 0 ] || continue
		[ -z "$(ls "$d/holders" 2>/dev/null)" ] || continue
		grep -q "^/dev/$n" /proc/mounts && continue
		echo "/dev/$n"
	done
}

b_describe() {
	n=${1#/dev/}
	gb=$(( $(cat "/sys/block/$n/size") * 512 / 1000000000 ))
	# virtio disks have no model file; that must not stop the script (set -e).
	model=$(sed 's/ *$//' "/sys/block/$n/device/model" 2>/dev/null) || true
	echo "$1  ${model:-(no model name)}  $gb GB"
}

# Asks for a password for a user, twice, and sets it. Not `passwd`: run by root, BusyBox
# passwd only warns about an empty or short password and then accepts it, and an account
# with an empty password is open to anyone at the console.
b_password() {
	trap 'stty echo; echo; exit 1' INT TERM
	while :; do
		stty -echo
		printf 'Password for %s (8 characters or more): ' "$1"
		IFS= read -r b_first
		printf '\nOnce more: '
		IFS= read -r b_second
		stty echo
		echo
		if [ "${#b_first}" -lt 8 ]; then
			echo "That is shorter than 8 characters."
		elif [ "$b_first" != "$b_second" ]; then
			echo "The two were not the same."
		else
			break
		fi
	done
	trap - INT TERM
	# printf is part of the shell, so the password is never an argument of a process.
	printf '%s:%s\n' "$1" "$b_first" | chpasswd > /dev/null
	unset b_first b_second
}

b_pick_disk() {
	set -- $(b_candidates)
	# A disk named in advance passes the same checks: it can't be the stick we booted from.
	if [ -n "${BALAUR_DISK:-}" ]; then
		case " $* " in *" $BALAUR_DISK "*) ;; *) b_die "$BALAUR_DISK is not a disk Balaur OS can take (candidates: ${*:-none})" ;; esac
		disk=$BALAUR_DISK
		return
	fi
	if [ $# -eq 0 ]; then
		b_die "found no disk to install on (each one is mounted, in use, optical or empty)"
	elif [ $# -eq 1 ]; then
		disk=$1
	else
		echo "More than one disk could take Balaur OS:"
		for x; do echo "  $(b_describe "$x")"; done
		printf 'Type the one to erase (for example %s): ' "$1"
		read -r disk
		case " $* " in *" $disk "*) ;; *) b_die "$disk is not one of them" ;; esac
	fi
}

b_main() {
	set -eu
	[ "$(id -u)" = 0 ] || b_die "run this as root"
	# The live ISO runs from RAM. Anywhere else, refuse: this script erases a whole disk.
	grep -q '^[^ ]* / tmpfs ' /proc/mounts \
		|| b_die "this is not Alpine's live ISO (/ is not in RAM); refusing to erase a disk"

	# The password is typed by the person, on a terminal: there is no preset one.
	[ -t 0 ] || b_die "this needs a terminal: it asks for the password of the user balaur"

	b_pick_disk
	echo
	echo "Balaur OS will ERASE this whole disk:"
	echo "  $(b_describe "$disk")"
	if [ "${BALAUR_YES:-}" != 1 ]; then
		printf 'Press Enter to erase it and install, or Ctrl+C to stop. '
		read -r _
	fi

	# The same steps setup-alpine takes, with Balaur's answers. Everything set up here, on the
	# live system, is copied onto the disk by setup-disk at the end: the changed /etc (users,
	# passwords, services) and every package in /etc/apk/world.
	b_say "Keyboard, hostname, device manager"
	if [ -n "${BALAUR_KEYMAP:-}" ]; then setup-keymap $BALAUR_KEYMAP; fi
	setup-hostname balaur
	rc-service --quiet hostname restart || true
	setup-devd -C mdev

	b_say "Network (DHCP)"
	# setup-alpine -f brought the network up to fetch this file, and its DHCP client may still
	# be waiting for a lease (a netcup VPS, a laptop on USB tethering). Restarting the network
	# then fails ("Call to flock failed") and, under set -e, stopped the install while the lease
	# arrived seconds later. So the network is never restarted here: the config is written, and
	# the script waits for the lease that is already coming.
	# A config that names an interface is kept: the person chose it with setup-interfaces (a
	# Wi-Fi network, a phone), or setup-alpine -f did. `setup-interfaces -a` would replace it
	# with the first interface that has a link. It is the one written here otherwise.
	if grep -v '^iface lo ' /etc/network/interfaces 2> /dev/null | grep -q '^iface '; then
		echo "Keeping /etc/network/interfaces as it is set up."
	else
		setup-interfaces -a || true
	fi
	b_waited=0
	while [ "$b_waited" -lt 120 ]; do
		if ip route | grep -q '^default ' && wget -q -T 5 -O /dev/null "$BALAUR_SOURCE" 2>/dev/null; then break; fi
		[ "$b_waited" = 0 ] && echo "Waiting for the network (a phone's USB tethering can take a minute)..."
		sleep 3
		b_waited=$((b_waited + 3))
	done
	ip route | grep -q '^default ' || b_die "no network after 2 minutes: check the cable or the phone's USB tethering and run the line again (nothing was erased)"
	rc-update --quiet add networking boot
	# The same line setup-alpine writes.
	sed -i "s/^127\.0\.0\.1.*/127.0.0.1\tbalaur.localdomain balaur localhost.localdomain localhost/" /etc/hosts

	b_say "Time zone and clock"
	setup-timezone "${BALAUR_TZ:-Europe/Bucharest}"
	# Called directly: setup-alpine skips this step on a kvm-clock VM.
	setup-ntp busybox

	b_say "Services setup-alpine would enable"
	rc-update --quiet add seedrng boot || rc-update --quiet add urandom boot
	for svc in crond acpid; do
		if rc-service --exists "$svc"; then rc-update --quiet add "$svc"; fi
	done

	b_say "Package mirror"
	# -c: community too. The graphical session's packages are there, and Alpine upgrades
	# them, Firefox's security fixes included, only from a repository that is listed.
	setup-apkrepos -c -1
	# The mirror list starts with a plain http address; the same server speaks https.
	sed -i 's|^http://|https://|' /etc/apk/repositories
	apk update --quiet

	b_say "User balaur"
	# Not in the input group: it would let the user read every keystroke on the machine.
	# A second run of this script, after one that stopped half-way, finds the user there.
	if ! id balaur > /dev/null 2>&1; then
		if [ -n "$BALAUR_SSH_KEY" ]; then
			setup-user -a -g audio,video,netdev -k "$BALAUR_SSH_KEY" balaur
		else
			setup-user -a -g audio,video,netdev balaur
		fi
	fi
	# setup-user -a writes "permit persist :wheel". With `persist`, one typed password lets
	# every doas call of the next minutes through unasked, the agent's included. Without it,
	# each command run as root takes the password again: the password approves one command.
	sed -i 's/^permit persist :wheel$/permit :wheel/' /etc/doas.d/20-wheel.conf
	if grep -qs '^[^#]*persist' /etc/doas.conf /etc/doas.d/*.conf; then
		b_die "a doas rule still has 'persist'; look at /etc/doas.d"
	fi
	# setup-disk copies the live system through `lbu package`, which takes /etc and only the
	# paths added with `lbu add`. setup-alpine adds every home folder; without it balaur's
	# home, and its SSH key, would not reach the disk.
	lbu add /home/balaur
	# tmux reads ~/.tmux.conf when its server starts: load the tmux part of each extension,
	# the shipped ones and the person's (skills/tmux-extensions.md).
	cat > /home/balaur/.tmux.conf <<-'EOF'
		# Balaur OS: the tmux.conf of every shipped and every plugged-in extension.
		source-file -q /usr/local/share/balaur/extensions/*/tmux.conf
		source-file -q ~/.balaur/extensions/*/tmux.conf
	EOF
	chown balaur:"$(id -gn balaur)" /home/balaur/.tmux.conf
	echo "Choose the password for the user balaur. You will type it to log in, and each time"
	echo "balaur asks to run a command as root."
	b_password balaur
	echo
	echo "A password for root: the rescue login, on the console only, for the day the balaur"
	echo "account is broken. Keep it on paper. balaur never asks for it and never needs it."
	printf 'Set one now? [Y/n] '
	read -r answer
	case $answer in
	[nN]*)
		passwd -l root > /dev/null
		echo "root stays locked: the rescue is then the Alpine USB stick."
		;;
	*) b_password root ;;
	esac

	b_say "The build tools, tmux, etckeeper and the manual pages"
	# tmux keeps interactive programs running for the agent (skills/terminals.md); etckeeper
	# puts /etc under git and commits around every apk run; docs brings `man` (mandoc) and the
	# manual page of every installed package, now and later (extensions/manuals);
	# mandoc-apropos keeps the index for `man -k` and rebuilds it after every apk run.
	apk add bash git rust cargo build-base jq tmux etckeeper docs mandoc-apropos
	# With Wi-Fi, the two tools Alpine's setup-interfaces installs when it is asked for a Wi-Fi
	# network, here while the network is up: on the installed system, `doas setup-interfaces`
	# then connects to Wi-Fi with no network to fetch them from. setup-disk adds the chip's
	# firmware and wireless-regdb by itself.
	if [ -n "$(ls -d /sys/class/net/*/phy80211 2> /dev/null)" ]; then
		apk add iw wpa_supplicant
	fi
	if [ "${BALAUR_GUI:-1}" != 0 ]; then
		b_say "The graphical session: sway, foot, seatd"
		# sway and foot, with balaur in a window (extensions/gui), for the logins a console
		# cannot finish. libudev-zero takes the place of eudev-libs (apk swaps them): libinput
		# then finds the keyboard and the mouse from /sys, with no udev daemon. seatd hands
		# the screen and the input devices to the group seat. Firefox is not here: it is
		# installed when a login needs it (skills/logins.md).
		apk add sway foot seatd libudev-zero font-dejavu
		rc-update --quiet add seatd default
		addgroup balaur seat
	fi

	b_say "balaur: its source now, built on the disk the first time it runs"
	# Only the source is fetched here (half a megabyte). Building it now would compile in the
	# live system's RAM and copy the whole build onto the disk; the `balaur` command builds
	# it on the installed disk instead, the first time it is typed.
	rm -rf /home/balaur/balaur-os
	git clone --quiet ${BALAUR_REF:+--branch "$BALAUR_REF"} "$BALAUR_SOURCE" /home/balaur/balaur-os \
		|| b_die "could not fetch balaur's source from $BALAUR_SOURCE (nothing was erased)"
	# The crates it builds from, fetched now, so that the first build on the disk needs no
	# network: after a reboot the network may not be up yet (a phone's tethering is off
	# again, Wi-Fi not set up). For its one target only, and without the unpacked copies
	# (registry/src), which cargo makes again from the downloaded files: about 20 MB, not 200.
	CARGO_HOME=/home/balaur/.cargo cargo fetch --locked --target x86_64-alpine-linux-musl \
		--manifest-path /home/balaur/balaur-os/balaur/Cargo.toml \
		|| b_die "could not fetch the crates balaur is built from (nothing was erased)"
	rm -rf /home/balaur/.cargo/registry/src
	chown -R balaur:"$(id -gn balaur)" /home/balaur/balaur-os /home/balaur/.cargo
	# The command, and root's copy of the extensions and skills (the permission gate among
	# them), which the agent can read but not change. Like the home folder, files outside
	# /etc reach the disk only through `lbu add`.
	install -D -m 755 /home/balaur/balaur-os/install/balaur /usr/local/bin/balaur
	install -D -m 755 /home/balaur/balaur-os/install/balaur-ship /usr/local/bin/balaur-ship
	# The head balaur starts at boot, before anyone logs in (install/balaur.start). A file in
	# /etc/local.d is Alpine's own way to run something at boot, through OpenRC's `local`
	# service: no service of our own, and nothing of Alpine's is changed.
	install -D -m 755 /home/balaur/balaur-os/install/balaur.start /etc/local.d/balaur.start
	# The same way, the script that brings the network up when the interface
	# appears after the boot-time `networking` service ran (a Wi-Fi driver
	# loads its firmware for seconds before its interface exists).
	install -D -m 755 /home/balaur/balaur-os/install/balaur-net.start /etc/local.d/balaur-net.start
	rc-update --quiet add local default
	/usr/local/bin/balaur-ship /home/balaur/balaur-os > /dev/null
	lbu add /usr/local/bin/balaur /usr/local/bin/balaur-ship /usr/local/share/balaur
	# A drop-in, not a change to /etc/passwd or /etc/shells: /etc/profile reads it at each
	# login. On the main console (tty1) and the serial console, it runs balaur in place of the
	# login shell, so leaving balaur logs out. The balaur command joins the head balaur in
	# the tmux session "balaur", which runs since boot (/etc/local.d/balaur.start), or starts
	# it (install/balaur): Ctrl+D logs out and leaves balaur running (extensions/head), and
	# the next login comes back to it. tmux draws the status rows of the shipped extensions (the
	# keys to know, a spinner while balaur works). Without tmux, balaur runs alone. On tty1 of a
	# machine with a screen, the `gui` extension's session runs first: sway, with balaur in a
	# foot window; its README says when it does not start. The getties stay
	# as Alpine ships them, and tty2, SSH, tmux's own windows and root keep a plain shell:
	# the ways in when balaur cannot start.
	cat > /etc/profile.d/balaur.sh <<-'EOF'
		if [ -t 1 ] && [ -z "${TMUX:-}" ] && [ "$(id -u)" != 0 ]; then
			case $(tty) in
			/dev/tty1 | /dev/ttyS0)
				echo "Balaur OS. You join balaur, which runs in the tmux session balaur. Ctrl+D logs"
				echo "you out and balaur keeps running; Ctrl+B then Q quits it."
				echo "The first time, it builds itself (a few minutes), then asks for a"
				echo "model server's URL, API key and model. For a plain shell, log in on tty2"
				echo "(Ctrl+Alt+F2). If balaur ever refuses every command after changing its own"
				echo "extensions, stop it there (tmux kill-session -t balaur) and run balaur --safe."
				echo
				# On tty1 of a machine with a screen: sway, with balaur in a window. The login
				# ends with sway; when sway cannot start or fails, balaur runs here instead.
				gui=/usr/local/share/balaur/extensions/gui/session
				if [ "$(tty)" = /dev/tty1 ] && [ -x "$gui" ]; then
					"$gui" && exit
				fi
				balaur
				exit
				;;
			esac
			echo "Balaur OS. Type balaur to talk to the agent."
			echo "If it ever refuses every command after changing its own extensions:"
			echo "tmux kill-session -t balaur, then balaur --safe"
			echo
		fi
	EOF

	b_say "SSH"
	# Written whether or not SSH is installed now: if openssh is added later, it starts with
	# keys only. (A password login would hand the machine to whoever guesses the password.)
	mkdir -p /etc/ssh/sshd_config.d
	cat > /etc/ssh/sshd_config.d/balaur.conf <<-'EOF'
		# Balaur OS: keys only, and never root.
		PasswordAuthentication no
		KbdInteractiveAuthentication no
		PermitRootLogin no
	EOF
	if [ -n "$BALAUR_SSH_KEY" ]; then
		setup-sshd openssh
	else
		setup-sshd none
	fi

	if [ "$(cat /sys/class/dmi/id/sys_vendor 2>/dev/null)" = QEMU ]; then
		b_say "QEMU VM: develop on simpledrm, the driver the real PC uses"
		printf '# Dev VM: keep bochs from replacing simpledrm (PLAN.md)\nblacklist bochs\n' \
			> /etc/modprobe.d/balaur-vm.conf
	fi

	b_say "Installing onto $disk"
	# Keep every package apk downloads from now on, in /var/cache/apk on the disk: an upgrade
	# that goes wrong can then be undone with the older file, with no network. The link is
	# relative, so that setup-disk, which installs into the mounted disk, follows it there
	# and not into this live system's RAM.
	ln -sfn ../../var/cache/apk /etc/apk/cache
	# /bin, /sbin and /lib as links into /usr: the layout Alpine is moving every system to.
	# A new install opts in here; a later move would be a migration.
	export BOOTSTRAP_USR_MERGED=1
	# History for /etc (etckeeper), started after every change above, so that the first
	# commit is the system as installed. The repository
	# is /etc itself, readable by root alone (it holds /etc/shadow) and never given a remote.
	# setup-disk still writes a few files on the disk (fstab); etckeeper commits those before
	# the first apk run.
	etckeeper init > /dev/null
	git -C /etc config user.name root
	git -C /etc config user.email root@balaur
	etckeeper commit "Balaur OS as installed" > /dev/null

	# ERASE_DISKS must be in the environment and match the disk list exactly to skip the prompt.
	ERASE_DISKS="$disk" setup-disk -m sys "$disk"

	b_say "Done"
	echo "Balaur OS is on $disk. Remove the USB stick (or the ISO) and reboot."
	echo "Log in as balaur with the password you chose: balaur starts by itself."
	if [ "${BALAUR_REBOOT:-}" = 1 ]; then reboot; fi
}

# exit, not return: when setup-alpine runs this file, it must not continue with its own steps.
b_main
exit 0
