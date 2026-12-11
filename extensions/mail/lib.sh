# Shared by ./run (the tell tool), ./deliver and ./parent (the hooks); sourced, never run.
# Who a balaur is for mail, and how a message gets into an inbox. Everything is a file in
# one folder, so `ls` and `cat` show all of it:
#   NAME.inbox   the mail for NAME: one JSON object on each line ({from, at, text}). Lines
#                are only ever added, each under a lock, so two senders never mix.
#   NAME.read    how many of those lines NAME was handed. Only NAME's own hooks write it.
#   NAME.parent  the name of the balaur that started NAME, when that is not the head.
home=${BALAUR_HOME:-$HOME/.balaur}
box=$home/agents

# A name is letters, digits, _ and -: it is part of a file name and of a tmux channel.
valid() {
	case $1 in "" | *[!A-Za-z0-9_-]*) return 1 ;; esac
}

# name_of <session log>: the mail name of the balaur that writes that log. The head's log is
# session.jsonl in balaur's folder. A sub-agent's is agents/NAME.jsonl. A balaur with any
# other log (a trial with --session /tmp/x.jsonl) has no name, and prints nothing.
name_of() {
	case $1 in
	"$home/session.jsonl") echo head ;;
	"$box"/*.jsonl)
		n=${1#"$box"/}
		n=${n%.jsonl}
		! valid "$n" || [ "$n" = head ] || echo "$n"
		;;
	esac
}

# parent_of <name>: who started it. The head, unless NAME.parent names another balaur. The
# head itself has none.
parent_of() {
	[ "$1" != head ] || return 1
	p=$(head -n 1 "$box/$1.parent" 2> /dev/null) || p=
	valid "$p" && [ "$p" != "$1" ] || p=head
	echo "$p"
}

# unread <name>: prints "<lines in the inbox> <lines already handed over>". An inbox that
# was emptied or deleted by hand starts again from its first line.
unread() {
	total=0
	[ ! -f "$box/$1.inbox" ] || total=$(($(wc -l < "$box/$1.inbox")))
	seen=$(head -n 1 "$box/$1.read" 2> /dev/null) || seen=
	case $seen in "" | *[!0-9]*) seen=0 ;; esac
	[ "$seen" -le "$total" ] || seen=0
	echo "$total $seen"
}

# post <to> <from> <text>: one more line in <to>'s inbox. Only the owner may read it, like
# the session logs beside it. Mail for the head is counted on tmux's status row (tmux.conf).
post() {
	mkdir -p "$box"
	line=$(jq -cn --arg from "$2" --arg at "$(date '+%Y-%m-%d %H:%M')" --arg text "$3" '{from: $from, at: $at, text: $text}')
	(
		umask 077
		exec 9>> "$box/$1.inbox"
		flock 9
		printf '%s\n' "$line" >&9
	)
	if [ "$1" = head ]; then
		set -- $(unread head)
		tmux set-option -g @balaur_mail "$(($1 - $2))" 2> /dev/null || true
	fi
}
