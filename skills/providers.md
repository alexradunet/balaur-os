description: How balaur reaches a model, how to add a model server (hosted or self-hosted), and where API keys live.

# Model providers

balaur speaks one wire protocol: OpenAI-style **Chat Completions**
(`POST <base_url>/chat/completions`, streamed). It is the shape most model servers
share. Self-hosted ones speak it (llama.cpp's `llama-server`, vLLM, Ollama, LM Studio,
LiteLLM), and so do many hosted services. A server that speaks something else can be put
behind a translating proxy such as LiteLLM; balaur itself never learns another protocol.

Nothing about any one company is built in. A *provider* is a small file you write.

## Adding one

Write `~/.config/balaur/providers/<name>.json`:

    {
      "base_url": "http://192.168.1.20:8080/v1",
      "model": "the-model-name-the-server-expects",
      "about": "llama.cpp on the desktop"
    }

| Field | Meaning |
| --- | --- |
| `base_url` | Everything before `/chat/completions`, usually ending in `/v1` |
| `model` | The model name the server expects |
| `key_env` | Optional: an environment variable that holds the API key |
| `extra` | Optional: fields added to every request, such as `{"max_tokens": 8192}` or a server's own switches |
| `about` | Optional: a note shown by `balaur --providers` |

`balaur --providers` lists every provider and what it resolves to.

## Keys

A server on your own network usually needs no key: balaur then sends no
`authorization` header. For one that does, the key file holds just the key, readable
only by its owner:

    mkdir -p ~/.config/balaur/keys
    (umask 077; cat > ~/.config/balaur/keys/<name>)   # paste the key, Enter, Ctrl+D

balaur sends it as `authorization: Bearer <key>`. Keys never go in git, and you never
type them into a conversation: the person does that on the console themselves.

## Choosing one

With one provider file, it is used. With several: `balaur --provider NAME` for one run,
`echo NAME > ~/.config/balaur/provider` for the default, or `BALAUR_PROVIDER=NAME`, which
wins over the file. `BALAUR_MODEL` and `BALAUR_BASE_URL` override the chosen file's
fields for one run.

## What goes over the wire

- Each request is the system prompt (system.md plus each extension's prompt.md), the
  session's messages, and the current tools. All three are rebuilt before every request,
  so a new extension is live at once, and they stay byte for byte the same while nothing
  changes, which lets a server reuse its prompt cache.
- The session log, `~/.balaur/session.jsonl`, holds one Chat Completions message per line,
  exactly as sent. Reading it shows what the model saw, apart from the system prompt.
- Reasoning: if the server streams it as `reasoning_content` or `reasoning`, balaur shows
  it dimmed, keeps it in that same field, and sends it back with the message. Some models
  need their earlier reasoning to carry on a tool loop. Reasoning sent inside the content
  as "thinking" chunks is shown, not kept.
- Switching providers keeps the conversation going: the history has one shape everywhere.
  If a server rejects another server's tool-call ids, start fresh with `balaur --new`.
