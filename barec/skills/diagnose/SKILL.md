---
name: diagnose
description: Find out why something broke - a failed unit, a crash, a hang, a reset, slowness, no network, a
  full disk. Use for any "why is X broken/slow" question or an inbox report to look into.
---
# Diagnose

Look before you change anything; change one thing at a time; say what you found and what you think, apart.

1. `balaur-status` for the overview.
2. Logs, narrowest first:
   - a unit: `journalctl [--user] -u UNIT -b`, `systemctl [--user] status UNIT`
   - this boot by priority: `journalctl -b -p warning`; the kernel: `journalctl -k -b` (or `dmesg`)
   - the last boot (a crash or reset): `journalctl -b -1 -e`, `journalctl --list-boots`. A boot log that just
     stops, with no shutdown messages, is a hard reset or a hang.
   - crashes: `coredumpctl list`, `coredumpctl info PID`
   - root actions (yours too): `journalctl _COMM=sudo`
3. The usual suspects here:
   - **GPU (amdgpu, Strix 890M iGPU):** display hangs and resets on wake were DCN IPS, turned off in
     `etc/modprobe.d/amdgpu.conf` (check `cat /sys/module/amdgpu/parameters/dcdebugmask` = 2048). Look for
     `amdgpu` lines in `journalctl -k`. GTT size is in `etc/modprobe.d/ttm.conf`.
   - **Memory:** the model holds ~30 GB. `free -h`, `journalctl -k | grep -i oom`, `systemd-cgtop`.
   - **Disk:** `df -h`, `du -xh --max-depth=1 DIR | sort -h`, `btrfs filesystem usage /` (btrfs: df can
     mislead), `journalctl --disk-usage`.
   - **Network:** `nmcli`, `ip -br a`, `ip r`, `resolvectl status`, `ping -c3 1.1.1.1` then a name.
   - **Slowness:** `top -b -n1 | head -20`, `systemd-analyze blame`, `cat /proc/pressure/{cpu,memory,io}`.
4. Before blaming the latest change: `git -C ~/Projects/balaur log --since=...` and `dnf history list`.
5. Hardware info: `lscpu`, `lspci -k`, `lsblk -f`, `cat /sys/class/drm/card1/device/mem_info_{vram,gtt}_used`.

When a fix is found, apply it through the repo (apply-change skill) and say how it can be checked later.
