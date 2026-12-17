# Installed as ~/.bashrc.d/gui-host.sh (symlink, see ../install.sh).
# Logging in on tty2 starts the GUI host there (see bin/gui); Ctrl+C drops to a shell.
if [ "${XDG_VTNR-}" = 2 ] && [ -z "${TMUX-}" ] && [[ $- == *i* ]] && shopt -q login_shell; then
    gui --host
fi
