#!/usr/bin/env bash
# Build balaur.iso: Fedora's netinst ISO + iso/balaur.ks + this repo (committed state), via mkksiso.
# Needs lorax (mkksiso) and pykickstart (ksvalidator): build-time only, so not in packages.txt.
# Usage: iso/build.sh [OUTDIR]   (default ~/Downloads/balaur-iso; the Fedora ISO is cached there)
set -euo pipefail

REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT="${1:-$HOME/Downloads/balaur-iso}"
REL="$(rpm -E %fedora)"
URL="https://download.fedoraproject.org/pub/fedora/linux/releases/$REL/Everything/x86_64/iso"
mkdir -p "$OUT"
cd "$OUT"

# --- Fedora netinst ISO, checked against Fedora's signed CHECKSUM ---------------------------------
sums="$(curl -fsSL "$URL/" | grep -o "Fedora-Everything-$REL-[0-9.]*-x86_64-CHECKSUM" | head -1)"
curl -fsSLo CHECKSUM "$URL/$sums"
gpg --dearmor < "/usr/share/pki/rpm-gpg/RPM-GPG-KEY-fedora-$REL-primary" > fedora.gpg
gpgv --keyring ./fedora.gpg CHECKSUM
iso="$(grep -o "Fedora-Everything-netinst-x86_64-$REL-[0-9.]*\.iso" CHECKSUM | head -1)"
[ -e "$iso" ] || curl -fL -o "$iso" "$URL/$iso"
sha256sum -c --ignore-missing CHECKSUM

# --- Kickstart with packages.txt in it ------------------------------------------------------------
grep -v -E '^\s*(#|$)' "$REPO/packages.txt" > packages.list
sed "/^# @packages.txt@/r packages.list" "$REPO/iso/balaur.ks" > balaur.ks
ksvalidator balaur.ks

# --- The repo as committed (not the working tree), with origin pointing at GitHub -----------------
rm -rf balaur
git clone -q "$REPO" balaur
git -C balaur remote set-url origin "$(git -C "$REPO" remote get-url origin)"

rm -f balaur.iso
# sudo: mkksiso rewrites the boot config inside the EFI image (mkefiboot), which needs root.
sudo mkksiso -V "balaur-$REL" --ks balaur.ks --add balaur "$iso" balaur.iso
sudo chown "$(id -u):$(id -g)" balaur.iso
echo "Built $OUT/balaur.iso (from commit $(git -C balaur rev-parse --short HEAD))"
