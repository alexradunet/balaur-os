# Installed as ~/.bashrc.d/barec-console.sh (symlink, see ../install.sh).
# Logging in on tty3 opens barec in the tmux session `barec` (the same one `tmux attach -t barec`
# reaches from tty1 or SSH). Detach (prefix d) for a shell.
if [ "${XDG_VTNR-}" = 3 ] && [ -z "${TMUX-}" ] && [[ $- == *i* ]] && shopt -q login_shell; then
    tmux new-session -A -s barec -c "$HOME" barec
fi
