# Shared by ./session, ./run and ./browser; sourced, never run.
# Where the graphical session keeps its files, and how a command outside it finds sway.
#
# Wayland programs and sway put their sockets in XDG_RUNTIME_DIR. Alpine sets none without
# elogind, so the session uses the folder Alpine's Sway page gives: /tmp/<uid>-runtime-dir.
# The head balaur started at boot, outside the session, finds it by the same rule.
runtime=${XDG_RUNTIME_DIR:-/tmp/$(id -u)-runtime-dir}
# Firefox's profile for this session: logins stay while sway runs, and go when it ends.
profile=$runtime/firefox

# firefox_gone: Firefox no longer runs on the profile. The profile holds a link named lock,
# to 127.0.0.1:+<its pid>, which stays after Firefox ends: the pid tells.
firefox_gone() {
	l=$(readlink "$profile/lock" 2> /dev/null) || return 0
	! kill -0 "${l##*+}" 2> /dev/null
}

# sock: prints the socket of the sway that runs now, and fails when none does. sway names
# it sway-ipc.<uid>.<pid>.sock; a sway that crashed leaves its socket behind, so the pid in
# the name must be a live process.
sock() {
	for s in "$runtime"/sway-ipc."$(id -u)".*.sock; do
		[ -S "$s" ] || continue
		pid=${s%.sock}
		pid=${pid##*.}
		if kill -0 "$pid" 2> /dev/null; then
			echo "$s"
			return 0
		fi
	done
	return 1
}
