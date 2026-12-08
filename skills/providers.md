description: Which model providers balaur can use, how to add one (including a self-hosted model), and where API keys live.

# Model providers

balaur talks to a model through a *provider*. It speaks two wire protocols:

- **anthropic**: Anthropic's Messages API (`POST <base_url>/messages`).
- **openai**: OpenAI-style Chat Completions (`POST <base_url>/chat/completions`). Mistral
  speaks it, and so do most servers for self-hosted models: vLLM, llama.cpp's server,
  Ollama, LiteLLM, OpenRouter.

A provider is only a profile: protocol, base URL, model, and where its key comes from.
`balaur --providers` lists them and says which are ready.

| Built in | Protocol | Endpoint | Key |
| --- | --- | --- | --- |
| `anthropic` | anthropic | https://api.anthropic.com/v1 | `ANTHROPIC_API_KEY` or `~/.config/balaur/keys/anthropic` |
| `mistral` | openai | https://api.mistral.ai/v1 | `MISTRAL_API_KEY` or `~/.config/balaur/keys/mistral` |
| `mistral-vibe` | openai | https://api.mistral.ai/v1 | `MISTRAL_VIBE_API_KEY` or `~/.config/balaur/keys/mistral-vibe` |
| `openai-compatible` | openai | yours | optional |
| `anthropic-compatible` | anthropic | yours | optional |

## Choosing one

`balaur --provider mistral` for one run; `echo mistral > ~/.config/balaur/provider` to make
it the default; `BALAUR_PROVIDER=...` in the environment wins over the file.
`BALAUR_MODEL` and `BALAUR_BASE_URL` override the chosen profile's model and URL.

## Keys

A key file holds just the key, readable only by its owner:

    mkdir -p ~/.config/balaur/keys
    (umask 077; cat > ~/.config/balaur/keys/mistral)   # paste the key, Enter, Ctrl+D

Keys never go in git, and you never type them into a conversation: the person does that
on the console themselves.

## Adding a provider, such as a model you host yourself

Write `~/.config/balaur/providers/<name>.json`:

    {
      "protocol": "openai",
      "base_url": "http://192.168.1.20:8080/v1",
      "model": "the-model-name-the-server-expects",
      "about": "llama.cpp on the desktop"
    }

Optional fields: `key_env` (an environment variable holding the key), `key_required`
(true to refuse to start without one). Without `key_env`, the key is read from
`~/.config/balaur/keys/<name>` if it exists. A file named like a built-in profile changes
only the fields it sets, for example `{"model": "..."}` in `mistral.json`.

## What differs between protocols

- With Anthropic's own API, balaur turns on adaptive thinking, prompt caching, the refusal
  fallback, and adds tools mid-session without breaking the cache. With an
  Anthropic-compatible server it sends only the plain Messages fields.
- With the openai protocol, reasoning text is shown but not kept (the protocol can't send
  it back), and a tool added mid-session is simply part of the next request's tool list.
- A session keeps everything in Anthropic's message shape, so you can switch providers and
  keep talking. Tool-call ids from one provider are sent as-is to another; if a provider
  rejects them, start a fresh session with `balaur --new`.
