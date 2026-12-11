# look.awk: styles the lines that ./render hands over. A line that starts with the byte 01
# says what the lines after it are: thinking, text, call, result or user.
# What it prints may hold styles and the 16 colours only: balaur shows any other escape code
# as text. It never goes back on the screen, so each line is styled when it is whole.

BEGIN {
	RESET = "\033[0m"
	# The words a style is written with, and the number each has in an escape code.
	sgr["bold"] = 1; sgr["dim"] = 2; sgr["italic"] = 3; sgr["underline"] = 4; sgr["reverse"] = 7
	n = split("black red green yellow blue magenta cyan white", colours, " ")
	for (i = 1; i <= n; i++) {
		sgr[colours[i]] = 29 + i
		sgr["bright-" colours[i]] = 89 + i
	}
	# The settings, before look.conf changes them.
	set("heading", "bold cyan"); set("bold", "bold"); set("code", "yellow")
	set("codeblock", "yellow"); set("quote", "dim"); set("bullet", "•")
	set("thinking", "dim"); set("call", "cyan"); set("call_mark", "▸")
	set("result", "dim"); set("error", "red"); set("result_lines", "6")
	set("user", "bold"); set("user_mark", "›")
	while ((getline line < conf) > 0)
		if (line !~ /^[ \t]*(#|$)/ && match(line, /^[ \t]*[a-z_]+[ \t]+/)) {
			name = substr(line, 1, RLENGTH)
			gsub(/[ \t]/, "", name)
			if (name in text)
				set(name, substr(line, RLENGTH + 1))
			else # balaur drops this; ./check and a run by hand show it
				print "look.conf: there is no setting named " name > "/dev/stderr"
		}
}

# One setting. `text` keeps the words as written (a mark, a number); `style` holds them as
# the escape code of a style, for the settings that are one. A word that is no style ("plain",
# "hide", a mark) adds nothing to the code.
function set(name, value,    words, n, i, codes) {
	sub(/[ \t]+$/, "", value)
	text[name] = value
	n = split(value, words, " ")
	codes = ""
	for (i = 1; i <= n; i++)
		if (words[i] in sgr)
			codes = codes (codes == "" ? "" : ";") sgr[words[i]]
	style[name] = codes == "" ? "" : "\033[" codes "m"
}

# `s` in a style, back to the style `base` after it. No style, no escape codes.
function in_style(name, s, base) {
	return style[name] == "" ? s : style[name] s RESET base
}

# `code` and **bold** inside a line. `base` is the style of the line around them.
function inline(s, base,    parts, n, i, out) {
	n = split(s, parts, "`")
	out = ""
	for (i = 1; i <= n; i++) {
		if (i % 2 == 0 && i < n)
			out = out in_style("code", parts[i], base)
		else # text, or a backtick that is never closed
			out = out bolds((i % 2 == 0 ? "`" : "") parts[i], base)
	}
	return out
}

function bolds(s, base,    out) {
	out = ""
	# Stars with a space inside them (2 ** 3 ** 4) are not bold.
	while (match(s, /\*\*[^* \t]([^*]*[^* \t])?\*\*/)) {
		out = out substr(s, 1, RSTART - 1) in_style("bold", substr(s, RSTART + 2, RLENGTH - 4), base)
		s = substr(s, RSTART + RLENGTH)
	}
	return out s
}

# The first n characters of s. BusyBox awk counts bytes, so a cut can land inside a UTF-8
# character: the bytes of it already taken are let go, and no half character is printed.
function cut(s, n,    t, c) {
	t = substr(s, 1, n)
	c = substr(s, n + 1, 1)
	if (c >= "\200" && c < "\300") {
		while ((c = substr(t, length(t))) >= "\200" && c < "\300")
			t = substr(t, 1, length(t) - 1)
		t = substr(t, 1, length(t) - 1)
	}
	return t
}

function say(line) {
	print line
	fflush()
}

# The end of a call or a result: both are drawn once they are whole.
function finish(    i, mark) {
	if (kind == "call") {
		mark = in_style("call", text["call_mark"] " " tool, "")
		if (lines == 1)
			say(mark " " (length(held[1]) > 160 ? cut(held[1], 160) " …" : held[1]))
		else {
			say(mark)
			for (i = 1; i <= lines; i++)
				say("  " held[i])
		}
	}
	if (kind == "result" && lines > text["result_lines"] + 0)
		say(in_style(paint, "  … " (lines - text["result_lines"]) " more lines", ""))
	lines = 0
}

substr($0, 1, 1) == "\001" {
	finish()
	split(substr($0, 2), field, "\t")
	kind = field[1]; tool = field[2]
	paint = field[3] == "true" ? "error" : "result"
	fence = 0
	next
}

kind == "thinking" {
	if (text["thinking"] != "hide")
		say(in_style("thinking", $0, ""))
	next
}

kind == "call" { held[++lines] = $0; next }

kind == "result" {
	if (++lines <= text["result_lines"] + 0)
		say(in_style(paint, "  " cut($0, 160), ""))
	next
}

# What the person typed, in a conversation shown again: an empty line, then the mark of the
# prompt and the text. It is drawn as typed, not as Markdown.
kind == "user" {
	if (++lines == 1)
		say("")
	say(in_style("user", (lines == 1 ? text["user_mark"] " " : "  ") $0, ""))
	next
}

# The model's reply, as Markdown. A table and a link stay as typed.
/^[ \t]*```/ { fence = !fence; next }
fence { say(in_style("codeblock", $0, "")); next }
match($0, /^#+ +/) { say(in_style("heading", inline(substr($0, RLENGTH + 1), style["heading"]), "")); next }
match($0, /^[ \t]*> ?/) { say(in_style("quote", "| " inline(substr($0, RLENGTH + 1), style["quote"]), "")); next }
match($0, /^[ \t]*[-*+] +/) {
	indent = $0
	sub(/[-*+].*/, "", indent)
	say(indent text["bullet"] " " inline(substr($0, RLENGTH + 1), ""))
	next
}
{ say(inline($0, "")) }

END { finish() }
