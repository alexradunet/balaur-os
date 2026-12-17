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
link bin/gui         "$HOME/.local/bin/gui"
link bin/clip        "$HOME/.local/bin/clip"
link bin/chromium    "$HOME/.local/bin/chromium"
link bin/llama-setup "$HOME/.local/bin/llama-setup"
link bash/gui-host.sh "$HOME/.bashrc.d/gui-host.sh"
link systemd/llama-server.service "$HOME/.config/systemd/user/llama-server.service"
# Starts at login once `llama-setup` has fetched the model (ConditionPathExists).
systemctl --user daemon-reload
systemctl --user enable llama-server.service
link systemd/novnc.service "$HOME/.config/systemd/user/novnc.service"
systemctl --user enable --now novnc.service

# Let Claude Code drive the `chromium` Chromium over DevTools (port 9222).
# Pinned: npx would otherwise run whatever npm serves as latest.
if command -v claude >/dev/null && ! claude mcp get chrome-devtools >/dev/null 2>&1; then
    claude mcp add -s user chrome-devtools -- \
        npx -y chrome-devtools-mcp@1.17.0 --browser-url=http://127.0.0.1:9222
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

if sysfile etc/kmscon/kmscon.conf; then
    echo "kmscon config changed: open another VT (Ctrl+Alt+F2) to try it, or"
    echo "  sudo systemctl restart kmsconvt@tty1   (ends the sessions on tty1)"
fi

# amdgpu (and ttm) load from the initramfs, so rebuild it to pick up the GTT limit.
if sysfile etc/modprobe.d/ttm.conf; then
    sudo dracut -f
    echo "GPU memory limit changed: takes effect after a reboot"
fi

# Key-only SSH. Not before a key is authorized, or remote login would lock out.
if [ -s "$HOME/.ssh/authorized_keys" ]; then
    if sysfile etc/ssh/sshd_config.d/40-balaur.conf; then
        sudo sshd -t && sudo systemctl reload sshd && echo "sshd: keys only now"
    fi
else
    echo "sshd: add a client key to ~/.ssh/authorized_keys, then re-run to turn off passwords"
fi

# noVNC from the LAN and WireGuard clients. The router forwards nothing, so this
# port never faces the internet.
if ! sudo firewall-cmd --query-port=6080/tcp >/dev/null; then
    sudo firewall-cmd --permanent --add-port=6080/tcp && sudo firewall-cmd --reload
fi

# Reload tmux if a server is running.
if command -v tmux >/dev/null && tmux info >/dev/null 2>&1; then
    tmux source-file "$HOME/.config/tmux/tmux.conf" && echo "tmux config reloaded"
fi
