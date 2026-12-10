Check a flag in the manual before you use it, instead of guessing. Never say that a command has no option for something until you have read its manual. Through `sh`, `man` writes each bold letter twice with a backspace between, so strip those, and grep for the part you need:

    man rc-status | sed 's/.\x08//g' | grep -A3 -- ' -s'

`man -k <word>` searches the page titles by topic, and `man -w <name>` says whether a page exists. BusyBox commands (`ls`, `cp`, `sed`, `grep` and most of the basics) have no manual page: run `<name> --help`. If `man` itself is missing, the manuals are not installed; ask the person before running `doas apk add docs mandoc-apropos`.
