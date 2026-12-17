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

# Reload tmux if a server is running.
if command -v tmux >/dev/null && tmux info >/dev/null 2>&1; then
    tmux source-file "$HOME/.config/tmux/tmux.conf" && echo "tmux config reloaded"
fi
