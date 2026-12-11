description: How balaur reaches a model, how to add a model server (hosted or self-hosted), where API keys live, and what to do when a server misbehaves.

# Model providers

balaur speaks one wire protocol: OpenAI-style **Chat Completions**
(`POST <base_url>/chat/completions`, streamed). It is the shape most model servers
share. Self-hosted ones speak it (llama.cpp's `llama-server`, vLLM, Ollama, LM Studio,
LiteLLM), and so do many hosted services. A server that speaks something else can be put
behind a translating proxy such as LiteLLM; balaur itself never learns another protocol.

Nothing about any one company is built into the protocol. A *provider* is a small file.

## The first run

With no provider yet, balaur asks on the console for three things, which the server's
own documentation gives:

1. the **base URL**, everything before `/chat/completions` (often ending in `/v1`);
2. the **API key**, typed without being shown, or Enter for a server that needs none;
3. the **model name**, spelled as the server spells it.

It then sends a short test prompt, with its tools, the way every real request goes.
Only when that works does it save the provider file (named after the server's address)
and the key (in `keys/<name>`, readable only by you). When it fails, balaur says why in
plain words and asks again, keeping the answers that were right:

| balaur says | It means |
| --- | --- |
| could not reach | Wrong address or port, the server is down, or no network |
| answered nothing | The server is still loading the model |
| refused the request | The key is missing, wrong, or for another server |
| does not accept the model name | It lists the names the server offers, from `<base URL>/models` |
| nothing at .../chat/completions | The base URL is wrong; it usually ends in `/v1` |

`balaur --setup` asks again later, to change the provider or add another; the newest one
becomes the default.

## Writing one by hand

Write `~/.config/balaur/providers/<name>.json`:

    {
      "base_url": "http://127.0.0.1:9931/v1",
      "model": "the-model-name-the-server-expects",
      "about": "llama-server on this machine"
    }

(9931 is `llama-server`'s default port; another machine on your network works the same
with its address.)

| Field | Meaning |
| --- | --- |
| `base_url` | Everything before `/chat/completions`, usually ending in `/v1` |
| `model` | The model name the server expects |
| `key_env` | Optional: an environment variable that holds the API key |
| `extra` | Optional: fields added to every request, such as `{"max_tokens": 8192}` or a server's own switches |
| `headers` | Optional: HTTP headers added to every request, such as `{"x-org": "7"}` |
| `idle_timeout` | Optional: seconds the server may stay silent before balaur gives up (default 300) |
| `context_window` | Optional: how many tokens to let a request grow to; shown next to the token counts. At 80% of it, balaur compacts the history before the next message. It may be lower than the model's maximum, to keep requests fast and cheap: the development VM uses 200000 for a model that reads 1048576 |
| `usage` | Optional: `false` stops balaur asking for token counts, for a server that rejects `stream_options` |
| `reasoning` | Optional: `"drop"` or a field name; see Reasoning below |
| `about` | Optional: a note shown by `balaur --providers` |

`balaur --providers` lists every provider and what it resolves to. A field balaur doesn't
know is reported when it starts, so a typo doesn't go unnoticed.

## Keys

A server on your own network usually needs no key: balaur then sends no
`authorization` header. For one that does, the key file holds just the key, readable
only by its owner:

    mkdir -p ~/.config/balaur/keys
    (umask 077; cat > ~/.config/balaur/keys/<name>)   # paste the key, Enter, Ctrl+D

balaur sends it as `authorization: Bearer <key>`. Keys never go in git, and you never
type them into a conversation: the person does that on the console themselves.

Be plain with the person about what this protects. The key is kept out of the session
log, out of command lines, and out of the environment of the commands you run (the
`key_env` variable of every provider file is not passed on). It is safe from other users of the machine. It
is not secret from you: you run as the same user and can read the file. Never read,
print or send a key file, and say so if a task would need it.

## Choosing one

With one provider file, it is used. With several: `balaur --provider NAME` for one run,
`echo NAME > ~/.config/balaur/provider` for the default, or `BALAUR_PROVIDER=NAME`, which
wins over the file. `BALAUR_MODEL` and `BALAUR_BASE_URL` override the chosen file's
fields for one run.

## Changing the model in a conversation

The person types `/model` at your prompt; you cannot run it. It lists the provider files,
then the models the server in use lists at `/models`, each with a number, and marks what
is in use:

    [saved providers]
      1 * local   local
      2   second  local
    [models that local lists]
      3 * local

`/model 2` or `/model second` changes to that provider, as its file describes it
(`BALAUR_MODEL` and `BALAUR_BASE_URL` do not reach it). The conversation goes on, and the
change lasts until balaur is quit: at the start the files decide again, so a lasting change
is `echo NAME > ~/.config/balaur/provider`. Nothing is sent to try the new model; the next
message shows whether it answers, and `/model` goes back. The `hints` row shows the model
in use.

Not tried on a server that lists more than one model: a number or a name from the second
list changes only the model and keeps the server, the key and the file's other settings.
balaur then does not know that model's context window, says so, and compacts nothing by
itself until `/compact` is typed; a provider file for that model, with `context_window`,
is the lasting way. (The core's tests cover this path with a server of their own.)

## What goes over the wire

- Each request is the system prompt (system.md plus each extension's prompt.md), the
  session's messages, and the current tools. All three are rebuilt before every request,
  so a new extension is live at once, and they stay byte for byte the same while nothing
  changes, which lets a server reuse its prompt cache.
- The session log, `~/.balaur/session.jsonl`, holds one Chat Completions message per line,
  exactly as the server that wrote it will get it back. Before each reply, a line like
  `{"origin": {"provider": "home", "model": "qwen"}}` says who wrote it.
- **The rule:** a reply goes back exactly as it came, every field included, to the same
  provider and model. Any other server gets only the standard fields: the text, and tool
  calls with an id, a name and arguments, their ids re-issued as 9 letters and digits.
  Servers attach things they need back (reasoning, a signature on a tool call), and strict
  servers reject fields that other servers invented, so this keeps both happy. Switching
  providers mid-conversation (`/model`) therefore just works.
- balaur asks for token counts (`stream_options`) and shows them after each reply:
  `[read 1200 of 32768 tokens (1000 from cache), wrote 5]`. "From cache" is the prompt
  cache at work.

## Reasoning ("thinking")

Some models think before they answer. balaur shows the thinking dimmed and keeps it
in the field the server used, so it goes back with the rest of the reply: several
models need their earlier reasoning to carry on a tool loop. Once a server has sent a
reasoning field, every earlier turn sent to it carries that field, empty if need be.

- `"reasoning": "drop"` sends every reply back with the standard fields only, for a
  server that chokes on its own reasoning (usually a proxy that renames fields).
- `"reasoning": "reasoning_content"` (or another field name) puts that field on every
  turn from the start, for a server that rejects a history without it, such as one you
  switch to mid-conversation.

## https and certificates

balaur checks a server's certificate against the list of public certificate authorities
built into it, not against Alpine's `/etc/ssl/certs`. A hosted service works as it is.
A server of your own with a self-made certificate can't be reached over `https://`
yet: use `http://` on a network you trust, or put it behind a name with a public
certificate.

## When something goes wrong

| What you see | Likely cause | Try |
| --- | --- | --- |
| `sent nothing for 300 s` | The server is still reading a long prompt (on a CPU this takes minutes) | Raise `idle_timeout`; a smaller model; a shorter history |
| `no longer fits the model's context window` | The conversation is longer than the server's context | `balaur --new`; give the server a bigger context (llama-server `-c`) |
| A tool call printed as text | The server's chat template or tool-call parser | A newer server build, or the model's own template |
| `[stopped: length]` | The reply hit the output limit | Raise `max_tokens` in `extra`, if it is set there |
| `[stopped: <something else>]` | The server ended the reply early for its own reason | Ask again; the reply so far is kept |
| 422 "extra inputs are not permitted" | A strict server and a field in `extra`, or token counts | Remove that field from `extra`, or set `"usage": false` |
| 401 or 403 | Missing or wrong key | Check `~/.config/balaur/keys/<name>` |
| 429 | Rate limit, or quota used up | balaur waits and retries rate limits; quota needs your account |
| `not with a stream of events` | The address answers, but is not a Chat Completions server (a login page, a proxy) | Check `base_url`; the message quotes what came |
| `could not reach ... certificate` | The server's certificate is not from a public authority | See "https and certificates" above |
| `is in use by another balaur` | A second balaur was started on the same session | Use the first one, or quit it |

balaur retries a request that failed for a passing reason (no answer, 408, 409, 429,
5xx), waiting as long as the server asks in seconds, up to two minutes. It stops at
once for a quota error, the same server error twice, a bad address or a bad
certificate, because waiting won't fix those.
