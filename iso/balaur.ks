# balaur installer: Fedora's own installer (Anaconda) with this kickstart baked in by iso/build.sh.
# Partial on purpose: Anaconda still asks for the disk, the user and the network.
# Name the user alex: etc/sudoers.d/balaur and the systemd units assume it.
# Packages come from the network (netinst ISO); this repo is on the ISO, copied in by %post.

lang en_US.UTF-8
keyboard --vckeymap=us --xlayouts='us'
rootpw --lock
timezone Europe/Bucharest --utc   # as install.sh sets it
network --hostname=balaur

# Same base as the original install (/root/anaconda-ks.cfg), plus packages.txt.
%packages
@^custom-environment
@networkmanager-submodules
@standard
# @packages.txt@ (build.sh puts the list here)
%end

# The repo on the ISO (mkksiso --add) goes to the first user's ~/Projects/balaur.
%post --nochroot --log=/mnt/sysroot/root/balaur-post.log
set -eu
user=$(awk -F: '$3 == 1000 {print $1}' "$ANA_INSTALL_PATH/etc/passwd")
[ -n "$user" ] || { echo "no user with uid 1000: repo not copied"; exit 0; }
home="$ANA_INSTALL_PATH/home/$user"
mkdir -p "$home/Projects" "$home/.bashrc.d"
cp -a /run/install/repo/balaur "$home/Projects/balaur"
# install.sh does the user half (links, units, barec) at the first interactive login; it needs
# a user session, which the installer has not. Kept until it succeeds once.
cat > "$home/.bashrc.d/balaur-firstrun.sh" <<'EOF'
# Placed by the balaur installer: runs install.sh at the first login, then removes itself.
if [[ $- == *i* ]] && ~/Projects/balaur/install.sh; then
    rm -f ~/.bashrc.d/balaur-firstrun.sh
    echo "balaur: set up. Log in again for tmux on tty1."
fi
EOF
chown -R 1000:1000 "$home/Projects" "$home/.bashrc.d"
%end
