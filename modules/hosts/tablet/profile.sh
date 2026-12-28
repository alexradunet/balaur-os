# Read by every new terminal on the tablet.
# One ssh-agent for all of them: the key's passphrase is asked once, until the app ends.
export SSH_AUTH_SOCK="$HOME/.ssh/agent"
ssh-add -l >/dev/null 2>&1 || [ $? -ne 2 ] || { rm -f "$SSH_AUTH_SOCK"; ssh-agent -a "$SSH_AUTH_SOCK" >/dev/null; }
setsid vault-watch >/dev/null 2>&1 </dev/null &
balaur_inbox=$(inbox --count)
[ -z "$balaur_inbox" ] || echo "inbox: $balaur_inbox unread"
unset balaur_inbox
