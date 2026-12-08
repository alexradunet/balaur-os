#!/bin/sh
# Balaur OS installer. Runs on Alpine's stock live ISO, as root, and installs onto the whole
# internal disk using only Alpine's own setup-* tools (Alpine as shipped: no custom ISO).
#
# At the live ISO's login prompt, log in as root (no password) and type one line:
#   VM:  setup-alpine -f http://10.0.2.2:8099/install.sh     (vm/vm.sh install serves it)
#   PC:  setup-alpine -f <URL of this file>
# setup-alpine brings the network up, downloads this file and runs it as an answer file
# (answer files are shell scripts). This script does the whole install and exits, so
# setup-alpine's own questions never come. Once the network is up, `sh install.sh` works too.
#
# Result: hostname balaur, DHCP, BusyBox ntpd, the CDN mirror, bash git rust cargo build-base jq,
# one admin user balaur (wheel + doas) with the password "balaur", root locked, balaur's source
# in ~balaur/balaur-os, and a `balaur` command that builds it the first time it runs. The only
# question is the disk to erase; Enter accepts the one it found.
#
# Settings, from the environment: BALAUR_DISK (/dev/...), BALAUR_TZ (Europe/Bucharest),
# BALAUR_KEYMAP ("us us"; default: the kernel's), BALAUR_SSH_KEY (installs openssh with that key,
# password logins off), BALAUR_YES=1 (erase the disk found without asking), BALAUR_REBOOT=1,
# BALAUR_SOURCE (the git repository to clone; default the public one).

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
	model=$(sed 's/ *$//' "/sys/block/$n/device/model" 2>/dev/null)
	echo "$1  ${model:-(no model name)}  $gb GB"
}

b_pick_disk() {
	if [ -n "${BALAUR_DISK:-}" ]; then
		[ -e "/sys/block/${BALAUR_DISK#/dev/}/device" ] || b_die "$BALAUR_DISK is not a disk"
		disk=$BALAUR_DISK
		return
	fi
	set -- $(b_candidates)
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

	b_pick_disk
	echo
	echo "Balaur OS will ERASE this whole disk:"
	echo "  $(b_describe "$disk")"
	if [ "${BALAUR_YES:-}" != 1 ]; then
		[ -t 0 ] || b_die "no terminal to confirm on; set BALAUR_YES=1 to skip the question"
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

	b_say "Network (DHCP on every wired interface)"
	setup-interfaces -a -r
	rc-update --quiet add networking boot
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

	b_say "Package mirror and the build tools"
	setup-apkrepos -1
	apk update --quiet
	apk add bash git rust cargo build-base jq

	b_say "User balaur"
	# Not in the input group: it would let the user read every keystroke on the machine.
	if [ -n "$BALAUR_SSH_KEY" ]; then
		setup-user -a -g audio,video,netdev -k "$BALAUR_SSH_KEY" balaur
	else
		setup-user -a -g audio,video,netdev balaur
	fi
	# setup-disk copies the live system through `lbu package`, which takes /etc and only the
	# paths added with `lbu add`. setup-alpine adds every home folder; without it balaur's
	# home, and its SSH key, would not reach the disk.
	lbu add /home/balaur
	# setup-user never sets a password, and -u would leave it empty: set the preset one.
	echo "balaur:balaur" | chpasswd
	passwd -l root
	# balaur, and every login shell until then, asks for the preset password to be changed.
	mkdir -p /etc/balaur
	: > /etc/balaur/default-password
	cat > /etc/profile.d/balaur-password.sh <<-'EOF'
		if [ -e /etc/balaur/default-password ]; then
			echo "Balaur OS: the password for balaur is still the preset one. Change it:"
			echo "  passwd && doas rm /etc/balaur/default-password"
		fi
	EOF

	b_say "balaur: its source now, built on the disk the first time it runs"
	# Only the source is fetched here (half a megabyte). Building it now would compile in the
	# live system's RAM and copy the whole build onto the disk; the `balaur` command below
	# builds it on the installed disk instead, the first time it is typed. A failed download
	# is not fatal: that first run clones it too.
	if git clone --quiet "$BALAUR_SOURCE" /home/balaur/balaur-os; then
		chown -R balaur:"$(id -gn balaur)" /home/balaur/balaur-os
	else
		echo "Could not fetch balaur's source now; the first run of balaur will."
	fi
	mkdir -p /usr/local/bin
	cat > /usr/local/bin/balaur <<-EOF
		#!/bin/sh
		# Balaur OS: start balaur, building it from ~/balaur-os the first time.
		repo=\${BALAUR_REPO:-\$HOME/balaur-os}
		bin=\$repo/balaur/target/x86_64-alpine-linux-musl/release/balaur
		if [ ! -x "\$bin" ]; then
		  [ -d "\$repo" ] || git clone $BALAUR_SOURCE "\$repo" || exit 1
		  echo "Building balaur from \$repo: only this once, it takes a few minutes."
		  (cd "\$repo/balaur" && cargo build --release) || exit 1
		fi
		exec "\$bin" "\$@"
	EOF
	chmod 755 /usr/local/bin/balaur
	# Like the home folder, a file outside /etc reaches the disk only through `lbu add`.
	lbu add /usr/local/bin/balaur
	cat > /etc/motd <<-'EOF'
		Welcome to Balaur OS.

		Type balaur to talk to the agent. The first time, it builds itself from
		~/balaur-os (a few minutes), then asks for a model server's URL, API key
		and model, and checks them with a test prompt.

	EOF

	b_say "SSH"
	if [ -n "$BALAUR_SSH_KEY" ]; then
		setup-sshd openssh
		mkdir -p /etc/ssh/sshd_config.d
		cat > /etc/ssh/sshd_config.d/balaur.conf <<-'EOF'
			# Balaur OS: keys only. The preset password is public, so it must never open SSH.
			PasswordAuthentication no
			KbdInteractiveAuthentication no
			PermitRootLogin no
		EOF
	else
		setup-sshd none
	fi

	if [ "$(cat /sys/class/dmi/id/sys_vendor 2>/dev/null)" = QEMU ]; then
		b_say "QEMU VM: develop on simpledrm, the driver the real PC uses"
		printf '# Dev VM: keep bochs from replacing simpledrm (PLAN.md)\nblacklist bochs\n' \
			> /etc/modprobe.d/balaur-vm.conf
	fi

	b_say "Installing onto $disk"
	# ERASE_DISKS must be in the environment and match the disk list exactly to skip the prompt.
	ERASE_DISKS="$disk" setup-disk -m sys "$disk"

	b_say "Done"
	echo "Balaur OS is on $disk. Remove the USB stick (or the ISO) and reboot."
	echo "Log in as balaur with the password balaur; you will be asked to change it."
	echo "Then type balaur."
	if [ "${BALAUR_REBOOT:-}" = 1 ]; then reboot; fi
}

# exit, not return: when setup-alpine runs this file, it must not continue with its own steps.
b_main
exit 0
