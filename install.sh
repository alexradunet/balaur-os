#!/usr/bin/env bash
# Symlink the configs in this repo into place. Safe to re-run.
set -euo pipefail

REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

# --- Packages -------------------------------------------------------------------
# Install whatever from packages.txt is not installed yet.
mapfile -t wanted < <(grep -v -E '^\s*(#|$)' "$REPO/packages.txt")
missing=()
for pkg in "${wanted[@]}"; do
    rpm -q "$pkg" >/dev/null 2>&1 || missing+=("$pkg")
done
if [ ${#missing[@]} -gt 0 ]; then
    echo "Installing: ${missing[*]}"
    sudo dnf install -y --refresh "${missing[@]}"
else
    echo "All packages already installed"
fi

# --- Configs --------------------------------------------------------------------

link() {
    local src="$REPO/$1" dst="$2"
    mkdir -p "$(dirname "$dst")"
    if [ -e "$dst" ] && [ ! -L "$dst" ]; then
        mv -v "$dst" "$dst.bak.$(date +%Y%m%d%H%M%S)"
    fi
    ln -sfnv "$src" "$dst"
}

link tmux/tmux.conf "$HOME/.config/tmux/tmux.conf"
link bin/glyph-test  "$HOME/.local/bin/glyph-test"
link bin/play        "$HOME/.local/bin/play"
link bin/clip        "$HOME/.local/bin/clip"
link bin/cha-pane    "$HOME/.local/bin/cha-pane"
link bin/tmux-sixel  "$HOME/.local/bin/tmux-sixel"
link bin/llama-setup "$HOME/.local/bin/llama-setup"
link bin/barec       "$HOME/.local/bin/barec"
link bin/barec-session "$HOME/.local/bin/barec-session"
link bash/vt.sh     "$HOME/.bashrc.d/vt.sh"
link bash/editor.sh "$HOME/.bashrc.d/editor.sh"
link helix/config.toml "$HOME/.config/helix/config.toml"
rm -f "$HOME/.bashrc.d/gui-host.sh"   # renamed to vt.sh
rm -f "$HOME/.local/bin/gui" "$HOME/.local/bin/chromium"   # GUI removed: terminal only
link chawan/config.toml "$HOME/.config/chawan/config.toml"
link bin/balaur-status "$HOME/.local/bin/balaur-status"
link bin/barec-triage "$HOME/.local/bin/barec-triage"
link barec/AGENTS.md "$HOME/.config/barec/AGENTS.md"
link barec/SOUL.md   "$HOME/.config/barec/SOUL.md"
link barec/skills   "$HOME/.config/barec/skills"
link barec/jobs/check.md "$HOME/.config/barec/jobs/check.md"
link systemd/barec@.service "$HOME/.config/systemd/user/barec@.service"
link systemd/barec-check.timer "$HOME/.config/systemd/user/barec-check.timer"
link systemd/barec-triage@.service "$HOME/.config/systemd/user/barec-triage@.service"
link systemd/service.d/10-barec-triage.conf "$HOME/.config/systemd/user/service.d/10-barec-triage.conf"
link systemd/llama-server.service "$HOME/.config/systemd/user/llama-server.service"
# barec's own units get no triage: a failed triage or job is the model down, which llama-server's
# own triage reports. Masked as systemd.unit(5) shows: the drop-in's name linked to /dev/null.
for u in barec-triage@ barec@; do
    mkdir -p "$HOME/.config/systemd/user/$u.service.d"
    ln -sfn /dev/null "$HOME/.config/systemd/user/$u.service.d/10-barec-triage.conf"
done
# Reports from triage and the daily check; tmux counts the *.md here, barec moves them to done/.
mkdir -p "${XDG_STATE_HOME:-$HOME/.local/state}/balaur/inbox/done"
# API key for llama-server, which listens on the LAN. Generated once, never in the repo.
keys="$HOME/.config/llama-server/api-keys"
if [ ! -s "$keys" ]; then
    mkdir -p "$(dirname "$keys")"
    (umask 077; od -An -tx1 -N24 /dev/urandom | tr -d " \n" > "$keys")
    echo "llama-server API key created in $keys"
fi
# barec config: written once, not linked, as barec rewrites it (trusted folders).
# Server, model and window come from llama-server itself; the wrapper bin/barec supplies the key.
chmod 700 "$HOME/.config/barec"
if [ ! -e "$HOME/.config/barec/config.json" ]; then
    printf '{\n  "api_key_env": "LLAMA_API_KEY"\n}\n' > "$HOME/.config/barec/config.json"
fi
# Starts at login once `llama-setup` has fetched the model (ConditionPathExists).
systemctl --user daemon-reload
systemctl --user enable llama-server.service
systemctl --user enable --now barec-check.timer

# barec: built at a pinned commit, installed behind the bin/barec wrapper. Bump REV deliberately.
BAREC_REV=6ceb4bb175e10a77d5ae4bda0caf9f86607994ab
BAREC_SRC="$HOME/.local/src/barec"
if [ "$(cat "$HOME/.local/lib/barec/rev" 2>/dev/null)" != "$BAREC_REV" ]; then
    [ -d "$BAREC_SRC/.git" ] || git clone https://github.com/alexradunet/barec "$BAREC_SRC"
    git -C "$BAREC_SRC" fetch origin
    git -C "$BAREC_SRC" checkout --force "$BAREC_REV"
    make -C "$BAREC_SRC" -s install PREFIX="$HOME/.local/lib/barec"
    echo "$BAREC_REV" > "$HOME/.local/lib/barec/rev"
fi

# Chawan (`cha`): upstream's static build, pinned and checksummed (not in Fedora). Into ~/.local,
# so `man cha` finds its pages; cha finds its helpers in ../libexec/chawan. Bump both deliberately.
CHAWAN_VER=0.5.4
CHAWAN_SHA256=10bf24e1509e82bfaab98c610e7dae3b389eac7c40b2ab84dfc501068bb0c0b6
if ! "$HOME/.local/bin/cha" --version 2>/dev/null | grep -q "v$CHAWAN_VER "; then
    t="$(mktemp -d)"
    v="${CHAWAN_VER//./-}"
    curl -fsSL -o "$t/cha.tar.xz" \
        "https://git.sr.ht/~bptato/chawan/refs/download/v$CHAWAN_VER/chawan-$v-linux-amd64.tar.xz"
    echo "$CHAWAN_SHA256  $t/cha.tar.xz" | sha256sum -c --quiet
    tar xJf "$t/cha.tar.xz" -C "$t"
    r="$t/chawan-$v-linux-amd64"   # its Makefile wants build deps even to install: copy instead
    cp -a "$r/target/release/bin" "$r/target/release/libexec" "$HOME/.local/"
    for f in "$r"/doc/*.[157]; do install -D -m644 "$f" "$HOME/.local/share/man/man${f##*.}/${f##*/}"; done
    rm -rf "$t"
fi
# The chrome-devtools MCP server drove the GUI Chromium, which is gone.
if command -v claude >/dev/null && claude mcp get chrome-devtools >/dev/null 2>&1; then
    claude mcp remove -s user chrome-devtools
fi

# --- System configs (copied, root-owned) ------------------------------------------
# Copy $1 (repo path under etc/) to /$1 if it differs, backing up the old file.
sysfile() {
    local src="$REPO/$1" dst="/$1"
    if ! cmp -s "$src" "$dst"; then
        [ -e "$dst" ] && sudo cp -v "$dst" "$dst.bak.$(date +%Y%m%d%H%M%S)"
        sudo install -v -D -m 644 "$src" "$dst"
        return 0
    fi
    return 1
}

# Static hostname: without it the machine boots as "fedora" and takes its name from DHCP.
sysfile etc/hostname

if sysfile etc/kmscon/kmscon.conf; then
    echo "kmscon config changed: open another VT (Ctrl+Alt+F2) to try it, or"
    echo "  sudo systemctl restart kmsconvt@tty1   (ends the sessions on tty1)"
fi

# amdgpu (and ttm) load from the initramfs, so rebuild it to pick up their options.
gpu_changed=0
sysfile etc/modprobe.d/ttm.conf && gpu_changed=1
sysfile etc/modprobe.d/amdgpu.conf && gpu_changed=1
if [ "$gpu_changed" = 1 ]; then
    sudo dracut -f
    echo "GPU module options changed: take effect after a reboot"
fi

# A failed system service gets a barec triage report in alex's inbox, like the user ones.
triage_changed=0
sysfile etc/systemd/system/barec-triage@.service && triage_changed=1
sysfile etc/systemd/system/service.d/10-barec-triage.conf && triage_changed=1
mask=/etc/systemd/system/barec-triage@.service.d/10-barec-triage.conf
if [ "$(readlink "$mask")" != /dev/null ]; then
    sudo mkdir -p "$(dirname "$mask")" && sudo ln -sfn /dev/null "$mask"
    triage_changed=1
fi
[ "$triage_changed" = 1 ] && sudo systemctl daemon-reload

# Passwordless sudo, so barec can act on the system (validated first: a broken sudoers locks sudo).
if ! sudo cmp -s "$REPO/etc/sudoers.d/balaur" /etc/sudoers.d/balaur; then
    sudo visudo -cf "$REPO/etc/sudoers.d/balaur" \
        && sudo install -v -m 440 "$REPO/etc/sudoers.d/balaur" /etc/sudoers.d/balaur
fi

# Key-only SSH. Not before a key is authorized, or remote login would lock out.
if [ -s "$HOME/.ssh/authorized_keys" ]; then
    if sysfile etc/ssh/sshd_config.d/40-balaur.conf; then
        sudo sshd -t && sudo systemctl reload sshd && echo "sshd: keys only now"
    fi
else
    echo "sshd: add a client key to ~/.ssh/authorized_keys, then re-run to turn off passwords"
fi

# llama-server on the LAN (8080). Only LAN/WireGuard can reach it: the router forwards nothing.
if command -v firewall-cmd >/dev/null && ! sudo firewall-cmd --query-port=8080/tcp >/dev/null; then
    sudo firewall-cmd --permanent --add-port=8080/tcp && sudo firewall-cmd --reload
fi

# alex is in Brașov: the clock, the journal and the 09:00 daily check all follow the local zone.
if [ "$(timedatectl show -p Timezone --value)" != "Europe/Bucharest" ]; then
    sudo timedatectl set-timezone Europe/Bucharest && echo "time zone: Europe/Bucharest"
fi

# Reload tmux if a server is running.
if command -v tmux >/dev/null && tmux info >/dev/null 2>&1; then
    tmux source-file "$HOME/.config/tmux/tmux.conf" && echo "tmux config reloaded"
fi
