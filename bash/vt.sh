# Installed as ~/.bashrc.d/vt.sh (symlink, see ../install.sh). What each console gives at login:
#   tty1  tmux session `main`, the main interface; detaching or closing it logs out
#   tty2  a plain shell (nothing here)
#   tty3  the GUI host (see bin/gui); Ctrl+C drops to a shell
if [ -z "${TMUX-}" ] && [[ $- == *i* ]] && shopt -q login_shell; then
    case "${XDG_VTNR-}" in
    1) tmux new-session -A -s main && exit ;;   # on failure, stay in a shell to fix it
    3) gui --host ;;
    esac
fi
