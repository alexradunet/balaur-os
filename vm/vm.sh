#!/usr/bin/env bash
# The development VM: Alpine under QEMU with UEFI, its serial console on this terminal.
#   vm/vm.sh run [iso]        boot it (creates the disk and UEFI variables on first run);
#                             with "iso", boot the installer even when the disk has a system
#   vm/vm.sh stop             press the power button (ACPI); the guest shuts down cleanly
#   vm/vm.sh kill             pull the plug (QMP quit)
#   vm/vm.sh snap [name]      save a snapshot of the running VM (disk, RAM, devices)
#   vm/vm.sh snaps            list snapshots
#   vm/vm.sh restore <name>   go back to a snapshot (the VM must be running)
#   vm/vm.sh unsnap <name>    delete a snapshot (the VM must be running)
#   vm/vm.sh shot [file.png]  save the VM's display as a PNG (default vm/shots/<time>.png)
#   vm/vm.sh ssh [cmd...]     ssh into the guest through the forwarded port
#   vm/vm.sh qmp <cmd> [json] send one QMP command and print its reply
#   vm/vm.sh install          serve install/install.sh to the live ISO; prints the line to type
# Put the Alpine *standard* x86_64 ISO at vm/alpine.iso; it is attached while it is there.
# Check it first against the .sha256 file Alpine publishes beside it (README.md).
# Settings: VM_MEM (8G), VM_CPUS (4), VM_DISK_SIZE (32G), VM_SSH_PORT (2222), VM_USER (balaur),
# VM_ANSWERS_PORT (8099), VM_OVMF_CODE and VM_OVMF_VARS (the UEFI firmware; default Debian's paths).
# Needs on the host: qemu-system-x86, qemu-utils, ovmf, socat, jq, openssh-client, python3 (for
# install) and access to /dev/kvm.
#
# The VM is not a network sandbox: with QEMU's user-mode network the guest reaches every
# service listening on this machine's loopback, at 10.0.2.2.
set -euo pipefail
dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
disk="$dir/balaur.qcow2"
vars="$dir/OVMF_VARS.qcow2"
iso="$dir/alpine.iso"
# Sockets live in the runtime folder: unix socket paths must stay under 108 bytes.
# Never under /tmp, where any user could put a socket of that name first.
sock="${VM_QMP_SOCK:-${XDG_RUNTIME_DIR:-${XDG_STATE_HOME:-$HOME/.local/state}}/balaur-os/qmp.sock}"
mkdir -p "$(dirname "$sock")"
code="${VM_OVMF_CODE:-/usr/share/OVMF/OVMF_CODE_4M.fd}"
vars_template="${VM_OVMF_VARS:-/usr/share/OVMF/OVMF_VARS_4M.fd}"
ssh_port="${VM_SSH_PORT:-2222}"
# The VM's own SSH key lives outside the repository (secrets never go in it).
key="${XDG_STATE_HOME:-$HOME/.local/state}/balaur-os/vm_ed25519"

die() { echo "vm: $*" >&2; exit 1; }

ensure_key() {
  [[ -f "$key" ]] && return
  mkdir -p "$(dirname "$key")" && chmod 700 "$(dirname "$key")"
  ssh-keygen -q -t ed25519 -N "" -C "balaur-os dev vm" -f "$key"
}

# One QMP exchange: read the greeting, enter command mode, send the command, print the
# first reply that is not an event. QMP is JSON lines over the unix socket.
qmp() { # <execute> [arguments json]
  [[ -S "$sock" ]] || die "not running (no $sock)"
  local args="${2:-}" payload line reply=""
  [[ -n "$args" ]] || args='{}'
  payload="$(jq -nc --arg e "$1" --argjson a "$args" '{execute: $e, arguments: $a}')"
  coproc Q { socat - "UNIX-CONNECT:$sock" 2>/dev/null; }
  # Bash forgets the coprocess (its fds and Q_PID) once it exits; keep our own copies.
  local qpid="$Q_PID"
  exec {qin}<&"${Q[0]}" {qout}>&"${Q[1]}"
  read -r -t 5 line <&"$qin" || die "QMP did not greet (stale socket?)"
  echo '{"execute":"qmp_capabilities"}' >&"$qout"
  read -r -t 5 line <&"$qin" || die "QMP did not accept capabilities"
  echo "$payload" >&"$qout"
  while read -r -t 600 line <&"$qin"; do
    [[ "$line" == *'"event"'* ]] && continue
    reply="$line"
    break
  done
  exec {qout}>&- {qin}<&-
  kill "$qpid" 2>/dev/null || true
  # No reply (timeout, or QEMU closed the socket) is a failure, never a silent success.
  [[ -n "$reply" ]] || die "no reply from QMP to $1"
  printf '%s\n' "$reply"
  [[ "$reply" != *'"error"'* ]]
}

# The human monitor through QMP: savevm/loadvm/info have no plain QMP twin that is as simple.
# HMP reports failure as text in "return", so any text there is an error.
hmp() {
  local out text
  # qmp has already said why when it fails without a reply; an error reply is printed here.
  out="$(qmp human-monitor-command "$(jq -nc --arg c "$1" '{"command-line": $c}')")" || { [[ -z "$out" ]] || die "$out"; exit 1; }
  text="$(jq -r '.return // empty' <<<"$out")"
  [[ -z "$text" || "${2:-}" == print ]] || die "$text"
  printf '%s' "$text"
}

case "${1:-}" in
  run)
    [[ -r /dev/kvm && -w /dev/kvm ]] || die "/dev/kvm is not usable by $USER"
    [[ -r "$code" && -r "$vars_template" ]] \
      || die "no UEFI firmware at $code and $vars_template: install ovmf, or set VM_OVMF_CODE and VM_OVMF_VARS"
    [[ ! -S "$sock" ]] || ! socat -T1 - "UNIX-CONNECT:$sock" </dev/null >/dev/null 2>&1 \
      || die "already running ($sock answers)"
    [[ -f "$disk" ]] || qemu-img create -q -f qcow2 "$disk" "${VM_DISK_SIZE:-32G}"
    # The UEFI variables as qcow2, not raw: savevm refuses to run while any writable drive
    # cannot hold a snapshot, and the variables flash is a writable drive.
    [[ -f "$vars" ]] || qemu-img convert -f raw -O qcow2 "$vars_template" "$vars"
    # The disk boots first, so an installed system starts even with the ISO attached.
    # "run iso" swaps the order to reinstall.
    disk_boot=0 cd_boot=1
    if [[ "${2:-}" == iso ]]; then
      [[ -f "$iso" ]] || die "no installer at $iso"
      disk_boot=1 cd_boot=0
    fi
    cd_args=()
    if [[ -f "$iso" ]]; then
      cd_args=(-drive "if=none,id=cd,media=cdrom,readonly=on,file=$iso" -device "ide-cd,drive=cd,bootindex=$cd_boot")
    fi
    rm -f "$sock"
    exec qemu-system-x86_64 \
      -name balaur-os -machine q35,accel=kvm -cpu host \
      -smp "${VM_CPUS:-4}" -m "${VM_MEM:-8G}" \
      -drive "if=none,id=hd,format=qcow2,file=$disk" -device "virtio-blk-pci,drive=hd,bootindex=$disk_boot" \
      -drive "if=pflash,format=raw,readonly=on,file=$code" \
      -drive "if=pflash,format=qcow2,file=$vars" \
      "${cd_args[@]}" \
      -nic "user,model=virtio-net-pci,hostfwd=tcp:127.0.0.1:$ssh_port-:22" \
      -display none -serial mon:stdio \
      -qmp "unix:$sock,server=on,wait=off" ;;
  stop) qmp system_powerdown >/dev/null && echo "power button pressed" ;;
  kill) qmp quit >/dev/null; echo "stopped" ;;
  snap)
    name="${2:-snap-$(date +%Y%m%d-%H%M%S)}"
    hmp "savevm $name" >/dev/null && echo "saved $name" ;;
  snaps)
    # In a subshell: hmp's die must fall through to the offline listing, not end the script.
    if [[ -S "$sock" ]] && text="$(hmp "info snapshots" print 2>/dev/null)"; then printf '%s\n' "$text"
    elif [[ -f "$disk" ]]; then qemu-img snapshot -U -l "$disk"
    else die "no disk yet"; fi ;;
  restore)
    [[ -n "${2:-}" ]] || die "which snapshot? (vm/vm.sh snaps)"
    hmp "loadvm $2" >/dev/null && echo "restored $2" ;;
  unsnap)
    [[ -n "${2:-}" ]] || die "which snapshot? (vm/vm.sh snaps)"
    hmp "delvm $2" >/dev/null && echo "deleted $2" ;;
  shot)
    file="${2:-$dir/shots/$(date +%Y%m%d-%H%M%S).png}"
    mkdir -p "$(dirname "$file")"
    file="$(cd "$(dirname "$file")" && pwd)/$(basename "$file")"
    qmp screendump "$(jq -nc --arg f "$file" '{filename: $f, format: "png"}')" >/dev/null && echo "$file" ;;
  ssh)
    shift
    key_args=(); [[ -f "$key" ]] && key_args=(-i "$key" -o IdentitiesOnly=yes)
    exec ssh -p "$ssh_port" "${key_args[@]}" -o StrictHostKeyChecking=accept-new \
      -o UserKnownHostsFile="$dir/known_hosts" "${VM_USER:-balaur}@127.0.0.1" "$@" ;;
  qmp) shift; qmp "$@" ;;
  install)
    # QEMU's user-mode network shows the host's loopback to the guest as 10.0.2.2, so a
    # server bound to 127.0.0.1 here is reachable from the VM and from nowhere else.
    ensure_key
    port="${VM_ANSWERS_PORT:-8099}"
    serve="$(mktemp -d)"
    trap 'rm -rf "$serve"' EXIT
    pub="$(cat "$key.pub")"
    sed "s|^BALAUR_SSH_KEY=.*|BALAUR_SSH_KEY=\"$pub\"|" "$dir/../install/install.sh" > "$serve/install.sh"
    # A reinstall makes new host keys; forget the old one so vm.sh ssh does not refuse.
    ssh-keygen -q -R "[127.0.0.1]:$ssh_port" -f "$dir/known_hosts" 2>/dev/null || true
    echo "Serving install/install.sh (with this machine's VM key)."
    echo "Boot the installer (vm/vm.sh run iso), log in as root, and type:"
    echo
    echo "  setup-alpine -f http://10.0.2.2:$port/install.sh"
    echo
    echo "Ctrl+C here once it has been downloaded."
    python3 -m http.server --bind 127.0.0.1 --directory "$serve" "$port" ;;
  *) sed -n '2,23p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'; exit 2 ;;
esac
