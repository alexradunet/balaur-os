#!/usr/bin/env bash
# One reading for the cockpit, one fact per line.
#   probe.sh <workspace root> [slow]
# Fast (every few seconds): does QEMU answer on its QMP socket, does the guest's sshd
# answer. With "slow": the files, the snapshots, PLAN.md's open decisions, git.
root="$1"
# QEMU gives the probe its own QMP socket (vm/vm.sh), so a long savevm cannot blank the lamps.
main_sock="${VM_QMP_SOCK:-${XDG_RUNTIME_DIR:-/tmp}/balaur-os/qmp.sock}"
sock="$(dirname "$main_sock")/qmp-probe.sock"
[[ -S "$sock" ]] || sock="$main_sock" # a VM started before the probe socket existed
port="${VM_SSH_PORT:-2222}"

# QEMU greets every QMP client with a JSON line; a stale socket file does not.
if [[ -S "$sock" ]] && timeout 1 socat -T1 - "UNIX-CONNECT:$sock" </dev/null 2>/dev/null | grep -q '"QMP"'
then echo "qmp 1"; else echo "qmp 0"; fi

# QEMU itself listens on the forwarded port from the moment it starts, so a plain connect
# succeeds even with no sshd in the guest. Only the "SSH-" banner proves the guest answers.
banner="$(timeout 1 bash -c "exec 3<>/dev/tcp/127.0.0.1/$port && head -c 4 <&3" 2>/dev/null)"
[[ "$banner" == SSH- ]] && echo "ssh 1" || echo "ssh 0"

[[ "${2:-}" == slow ]] || exit 0

disk="$root/vm/balaur.qcow2"
[[ -f "$root/vm/alpine.iso" ]] && echo "iso 1" || echo "iso 0"
if [[ -f "$disk" ]]; then
  # The bytes the image really holds: a few hundred KB means nothing was ever installed.
  echo "disk $(qemu-img info -U --output=json "$disk" 2>/dev/null | jq -r '."actual-size" // 0')"
  # -U reads the image while QEMU has it open. Rows after the two header lines.
  mapfile -t rows < <(qemu-img snapshot -U -l "$disk" 2>/dev/null | tail -n +3)
  last=""; (( ${#rows[@]} )) && last="$(awk '{print $2}' <<<"${rows[-1]}")"
  echo "snaps ${#rows[@]} $last"
else
  echo "disk -1"; echo "snaps 0"
fi

plan="$root/PLAN.md"
echo "plan $(grep -c '^- \[ \]' "$plan" 2>/dev/null || true) $(grep -c '^- \[x\]' "$plan" 2>/dev/null || true)"

st="$(git -C "$root" status --porcelain=v2 --branch 2>/dev/null)"
echo "git $(grep -c -v '^#' <<<"$st" || true) $(sed -n 's/^# branch.head //p' <<<"$st")"
