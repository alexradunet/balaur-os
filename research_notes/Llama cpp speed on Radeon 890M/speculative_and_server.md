# Speculative decoding and llama-server settings for Qwen4-35B-A3B on the Radeon 890M (llama.cpp b13418, Vulkan)

Method: read-only checks of the installed build (`~/.local/bin/llama-server --help`), its source tree
(`~/.local/src/llama.cpp`, tag b13418: `docs/speculative.md`, `common/speculative.cpp`, `tools/server/README.md`,
`models/templates/Qwen4-35B-A3B.jinja`), about 3 days of `journalctl --user -u llama-server` logs
(248 completed requests, about 152K generated tokens, about 256K prompt tokens processed), and web sources. Nothing was
restarted, benchmarked or sent to the server. "Local log" below means those journal lines, analysed on 2026-12-19.
"Local source" means files in `/home/alex/.local/src/llama.cpp` at b13418.

## MTP draft tuning (--spec-draft-n-max / n-min / p-min); acceptance; does larger n help on a bandwidth-bound iGPU?

### Takeaway
MTP at n-max 2 is already near the best setting for this MoE. In real barec traffic each drafted token is accepted 64% of
the time, a mean of 2.37 tokens per step, and decode averages 25.3 tok/s. On MoE targets, n-max 3 is reported as only
+1–2% over n-max 2, because each verified draft token pulls in more experts. The cheap thing to try is `--spec-draft-n-max 3`
with `--spec-draft-p-min ~0.6–0.75`: it drafts the third token only when the head is confident. Expect about ±5%, not a
step change.

### Cited Findings
- **Local log (barec's real traffic):** 248 requests, 85,226 of 133,740 drafted tokens accepted, so the draft acceptance
  rate is 0.637. Mean accepted length is 2.37 tokens per target step, out of a maximum of 3 with n-max 2. Decode averages
  25.3 tok/s over 152K tokens. Short replies reach acceptance 0.80–0.82 and mean length 2.6, about 29–30 tok/s. Long
  replies of about 1,000 tokens drop to 0.59 acceptance and about 24–25 tok/s. — local journal (`draft acceptance = …`
  and `eval time` lines)
- **Qwen4's MTP is one head, chained:** the b13418 MTP driver has three modes. In Qwen4's (`qwen35 / qwen35moe` style,
  "a single trained MTP head"), `n_max` is **not** clamped to the number of heads, so n-max > 1 re-runs the one head
  autoregressively. The clamp `n_max = min(n_max, n_mtp_layers)` applies only to models with several chained heads
  (step35). The draft sampler is top-k 10. — local source `common/speculative.cpp` lines 1982–2091
- **p-min is honoured by MTP:** drafting stops at the first step whose top-candidate probability is below
  `--spec-draft-p-min` ("only collect very high-confidence draft tokens"). The default p-min is 0.00, so n-max tokens are
  always drafted. `--spec-draft-n-min` defaults to 0. — local source `common/speculative.cpp` ~line 2397; `llama-server --help`
- **p-min and probabilistic sampling:** p-min is ignored, with a warning, when `--spec-draft-sampling probabilistic` is
  used. The default is greedy, which this setup uses. — local source lines 3523–3540; commit 7874988b4 (#31294)
- **Strix Halo (Radeon 8060S, RADV Vulkan), Qwen3.6-35B-A3B MoE, Unsloth MTP GGUF:** baseline 54.85 tok/s, MTP n=2
  65.85 tok/s (1.20×, 77.7% acceptance), MTP n=3 66.95 tok/s (1.22×, 71.4%). Summarize reached 1.48×; a short creative
  poem only 1.05×. The page says the MoE gains less than the dense 27B, which got about 2×. Its explanation is that decode
  on an A3B MoE is already light, so the draft and verify overhead eats the savings. — [slb350 Strix benchmarks](https://slb350.github.io/strix-benchmarks/)
- **Another Strix Halo report, 35B MoE at full context, Vulkan:** 28.9 to 34.3 tok/s with MTP (+19%); ROCm MTP 37.5. —
  [Level1Techs Strix Halo inference notes](https://forum.level1techs.com/t/strix-halo-llm-inference-notes/249466/9)
  (community post, seen through search results only)
- **Dense 27B, RTX 3090:** the gain falls as n grows: +59.8% at n-max 2, +52.3% at n-max 3, +32.1% at n-max 5. —
  [search summary of qwen38-mtp / 3090 reports](https://github.com/sudoingX/qwen38-mtp) (seen through search results only)
- **Apple Metal, Qwen3.5-9B:** MTP was a net loss, up to 28% slower at n-max 6 with 43% acceptance. —
  [dev.to, llama.cpp's new MTP on macOS](https://dev.to/someoddcodeguy/llamacpps-new-mtp-on-macos-4ea0) (seen through search results only)
- **Acceptance by reply length and context:** 100% on a short 76-token coding reply versus about 75% on a 420-token
  planning reply (Qwen3.6-27B, n-max 2). The author pitches MTP for agent work: short tool calls, JSON, patches. —
  [jeanfbrito, Qwen3.6 MTP second pass](https://jeanfbrito.github.io/posts/qwen36-mtp-second-pass/) (May 2026, updated Sep 2026)
- **MTP cost in prefill:** one test saw prefill slow by 22% with MTP, 3,840 to 2,978 tok/s, which the author blames on a
  device-to-host roundtrip. Decode gained only 5% at 128K. — [MTP vs the others](https://victor-mtp-on-hf-endpoints.static.hf.space/index.html)
  (undated, hardware not given)
  - Later commits move this onto the device: "mtp: read the target hidden states from a device buffer" (a8fad21e9, #31927)
    and "share the compute buffers of a draft context with its target" (d316259b1, #34202). Both are in b13418.
- **Qwen4 on Strix Halo, llama.cpp Vulkan + MTP (Dec 2026):** 72 t/s code writing, 73 t/s file editing, prefill about
  1,150 t/s at 7K tokens, Q4_K_M. The post gives no MTP-off baseline and no n-max sweep. — [Framework community, Qwen4-35B-A3B on Strix Halo](https://community.frame.work/t/qwen4-35b-a3b-on-strix-halo-build-thinking-switch-speed/86692)

### Inferences
- The local numbers fit a per-position conditional acceptance of about 0.75 for draft token 1 and about 0.5 for draft
  token 2, since the mean of 2.37 = 1 + p1 + p1·p2. A third token would probably be accepted only 35–45% of the time.
  - Verifying 4 tokens instead of 3 on an A3B MoE loads more distinct experts, and on the 890M (about 120 GB/s LPDDR5X)
    that bandwidth is the bottleneck.
  - Plain n-max 3 is therefore likely neutral to slightly negative here. Strix Halo, with twice the bandwidth, saw only +1.7%.
- **Recommended A/B on the live unit (done by alex, not by this research):**
  1. Current: n-max 2, p-min 0.
  2. `--spec-draft-n-max 3 --spec-draft-p-min 0.7`.
  3. `--spec-draft-n-max 2 --spec-draft-p-min 0.5`, which may skip low-confidence second tokens in prose and thinking.
  - Compare the `tg` and `draft acceptance` lines over the same barec task. The server prints them per request, so no
    llama-bench is needed.
- n-min should stay 0. A forced minimum draft wastes verification width on a bandwidth-bound MoE.
- Long reasoning and prose replies are where acceptance sags (0.59). Short tool-call turns are where MTP pays best (0.80+).
  barec's workload already favours MTP.

### Gaps
- No published n-max or p-min sweep exists for **Qwen4** MTP specifically, or for the 890M or Strix Point. The closest
  are Qwen3.6-35B-A3B on Strix Halo, and dense models.
- The prefill penalty of MTP in b13418 on Vulkan is unmeasured here. The 22% figure predates the device-buffer commits.
- I didn't find whether the MTP draft context processes the whole prompt too, which would add cost to prefill. The commits
  suggest shared buffers but don't settle it.

## Alternatives and combinations: n-gram / lookup speculation, separate draft models (DFlash2), stacking with MTP

### Takeaway
b13418 accepts a comma-separated `--spec-type`, and n-gram drafters always take priority over model drafters. So
`--spec-type ngram-mod,draft-mtp` is valid: long n-gram drafts are used when the text repeats, and MTP covers everything
else. That suits an agent that echoes file contents, patches and tool arguments. A DFlash2 drafter trained for
Qwen4-35B-A3B exists (RadixArk) and b13418 supports it, but DFlash-family drafters can't be combined with each other.
Whether DFlash2 can run alongside MTP isn't shown, and no llama.cpp or iGPU speed numbers exist for it.

### Cited Findings
- **Valid spec types in b13418:** `none, draft-simple, draft-eagle3, draft-mtp, draft-dflash, draft-dspark,
  draft-dflash2, draft-lilicorr, ngram-simple, ngram-map-k, ngram-map-k4v, ngram-mod, ngram-cache`. The help text calls
  it a "comma-separated list of types of speculative decoding to use". — `llama-server --help` (local)
- **Docs:** "An implementation with draft model can be mixed with an implementation without draft model", and "If a
  draft model is combined with a draftless decoding the draftless decoding has higher precedence." Example:
  `--spec-type ngram-mod,ngram-map-k4v`. — local `docs/speculative.md`;
  upstream [docs/speculative.md](https://raw.githubusercontent.com/ggml-org/llama.cpp/master/docs/speculative.md)
- **How stacking works in code:**
  - The drafters are tried in a fixed order: ngram-simple, then ngram-map-k, ngram-map-k4v, ngram-mod, ngram-cache, then
    draft-simple, eagle3, MTP, the DFlash family. The first drafter that returns a non-empty draft wins for that step.
  - The draft is cut only to the room left in the context and the request (`get_n_draft_max`), not to
    `--spec-draft-n-max`. So an n-gram draft can be up to `--spec-ngram-mod-n-max` long (64 by default) even with MTP's
    n-max at 2.
  - — local source `common/speculative.cpp` lines 3380–3410 and 3621–3700; `tools/server/server-context.cpp` lines 609–627 and 3934–3965
- **DFlash drafters can't be combined:** "draft-dflash, draft-dflash2, draft-dspark and draft-lilicorr cannot be
  combined" (runtime error). — local source `common/speculative.cpp` ~line 3387
- **ngram-mod** (PR #19164, merged 2026-01-30):
  - A rolling LCG hash of the last n tokens is mapped to the next token, about 16 MB, with one pool shared by all slots.
  - It helps "mainly when the model is repeating existing text": iterating over code, reasoning models repeating their
    thinking in the answer, summarization.
  - "MoE models require long drafts". The recommended settings are `n-match 24, n-min 48, n-max 64`, which are also the
    b13418 defaults.
  - Reports vary a lot: about 0.90 acceptance repeating source code on gpt-oss-120b, but 0.04–0.63 on Qwen 30B logs.
    CRLF line endings sank acceptance to 0.11.
  - — [llama.cpp PR #19164](https://github.com/ggml-org/llama.cpp/pull/19164); local `docs/speculative.md`
- **ngram-map-k4v** is "experimental" and suggested for "a lot of longer repetitions", e.g. `size-n 8, size-m 8,
  min-hits 2, n-max 64`. **ngram-simple** is "the simplest self-speculative approach with minimal overhead", for
  rewriting source code. — local `docs/speculative.md`
- **ngram-cache at 128K on a synthesis task:** 32% acceptance and -17% decode (75 vs 90 tok/s), against +5% for MTP. The
  test's verdict is that n-gram speculation helps only when the output repeats prompt text. — [MTP vs the others](https://victor-mtp-on-hf-endpoints.static.hf.space/index.html)
- **Qwen4-35B-A3B DFlash2 drafter (RadixArk/Qwen4-35B-A3B-Dflash2):**
  - About 395M parameters, block of 8 (one anchor plus 7 proposals).
  - Reported mean acceptance length 4.35 (T=1.0) pooled; HumanEval/MBPP about 4.5; MT-Bench 2.8; SPEED-Bench coding about 3.9.
  - These numbers come from SGLang with an NVFP4 target on a GB300 and are not wall-clock speedups.
  - — [MindStudio, Dec 7 2026](https://www.mindstudio.ai/blog/qwen4-35b-dflash2-speculative-decoding/)
- **llama.cpp support for that drafter:** commit 6d44fea7e "qwen4 : Qwen4-35B-A3B - fix Dflash2 support (#33695)",
  dated 2026-12-16 and included in b13418. It adds conversion of the RadixArk checkpoint with the in-tree converter.
  Usage per the docs: `-md DFlash2.gguf --spec-type draft-dflash2 --spec-draft-n-max 7 -fa on`, with optional p-min
  truncation by the candidate selector. — local `git log` / `docs/speculative.md`
- **Agentic-workload rationale:** an MTP write-up frames the gain for coding agents as lower latency per tool step. —
  [jeanfbrito](https://jeanfbrito.github.io/posts/qwen36-mtp-second-pass/)
- **Local log:** no n-gram statistics lines appear, which fits MTP-only use.

### Inferences
- **Try `--spec-type ngram-mod,draft-mtp`, keeping `--spec-draft-n-max 2`.** It's cheap: about 16 MB, and the pool is
  shared across barec sessions.
  - When barec re-emits text already in context (file contents in edits, repeated tool arguments, an answer restating
    its thinking), a 48–64-token draft verified in one batch can multiply speed on those stretches. Otherwise MTP runs as now.
  - Risk: on a hybrid (recurrent) model, a long draft rejected early means a wide verify batch for nothing. Each verify
    batch of about 64 tokens costs roughly a few decode steps at about 340 tok/s pp. A run of misses could cut speed.
  - Measure it with the per-request `statistics ngram_mod: … #acc tokens` line that the server prints.
- Don't use `ngram-cache` or a short `ngram-simple`; the evidence says they lose on non-repetitive text.
- **DFlash2 is the only route with step-change potential:** acceptance length about 4–5 on code versus 2.37 now.
  - It would add a 395M BF16 drafter, about 0.8 GB, and must be converted locally from safetensors.
  - On a bandwidth-bound MoE iGPU, an 8-token verify block is costly, the same expert-union problem as MTP n-max.
  - It replaces MTP; stacking draft-mtp with draft-dflash2 isn't shown to be supported.
  - This is a "measure before adopting" item, and it adds a model download plus a conversion step, against the repo's
    few-moving-parts principle.
- A plain small draft model (`draft-simple`) is unlikely to beat built-in MTP: no Qwen4-tokenizer small model is cited,
  and it costs extra memory and bandwidth.

### Gaps
- I found no measurement anywhere of `ngram-mod,draft-mtp` stacked, or of DFlash2 under llama.cpp, on any hardware, let
  alone Vulkan iGPUs.
- It's unclear how the server rolls back recurrent state after a partly rejected long n-gram draft on Qwen4's hybrid
  layers, and what that costs. The commit "store the MTP conv snapshots of every recurrent model" (040ce199a) suggests
  snapshots are used.

## Prompt cache reuse: cache-ram, checkpoints, slots, cache-reuse, -np / kv-unified, swa-full

### Takeaway
Within a barec session, caching already works perfectly. Every follow-up request reuses the whole previous prompt plus
generation (f_keep = 1.000), and only the new tool output (about 1–2.3K tokens) is processed. The real losses come at
**session switches**:
- A new session that shares only the system prompt takes the slot holding a long conversation, because LCP similarity
  0.27 is above the 0.10 threshold, so the old one is pushed to the RAM cache.
- Because the model is hybrid, the shared system-prompt prefix can't be reused unless a checkpoint sits at that boundary,
  so the new session reprocesses its whole first prompt (about 2.3K tokens, about 6 s).
- The 8 GiB `--cache-ram` default holds only about 3 long conversations, and log entries of 1.0–2.9 GiB are being evicted.

Levers:
- A larger `--cache-ram`, within the free RAM (only about 13 GiB available now).
- `--cache-disk` (experimental, b13418) for resumes and restarts. It keeps checkpoints at the first and last user
  message, so the system prompt can be reused across conversations.
- Possibly `--slot-prompt-similarity` tuned so new sessions take an empty slot.
- `--cache-reuse` is irrelevant: KV shifting doesn't work on recurrent layers.

### Cited Findings
- **Local startup log:** `n_slots = 4, n_ctx_slot = 262144, kv_unified = 'true'`. With unified KV every slot can use the
  whole 256K pool; context isn't split into 4×64K. An earlier config showed `n_ctx_slot = 65536`. — local journal
- **kv-unified:** "use single unified KV buffer shared across all sequences (default: enabled if number of slots is auto)".
  `--kv-unified-per-slot N` sets a context limit per slot. — `llama-server --help` / local `tools/server/README.md` line 166
- **cache-idle-slots:** "save idle slots to the prompt cache on new task, and clear them when using unified KV (default:
  enabled, requires cache-ram)". — `llama-server --help`
- **cache-ram:** "-cram, --cache-ram N set the maximum cache size in MiB (default: 8192 …, -1 - no limit, 0 - disable)",
  see [PR #16391](https://github.com/ggml-org/llama.cpp/pull/16391). — `llama-server --help`
- **Local log, eviction:** `making room for prompt cache entry, removing oldest entry (size = 1034.041 MiB)` and
  `(size = 2905.219 MiB)`, seven such evictions in 3 days. — local journal
- **Local log, context checkpoints:** checkpoint lines show `pos_min == pos_max` and a fixed `size = 68.164 MiB` per
  checkpoint, a recurrent-state snapshot. They are created every few hundred to few thousand tokens and old ones erased
  ("erasing old context checkpoint"). — local journal
- **Checkpoint flags:** `-ctxcp, --ctx-checkpoints N` "max number of context checkpoints to create per slot (default:
  32)"; `-cms, --checkpoint-min-step N` "minimum spacing between context checkpoints in tokens (default: 8192, 0 = no
  minimum)". — `llama-server --help`; local README lines 167–168
- **Hybrid-model rule:** "with a hybrid or SWA model, a prompt that differs before the end can only be reused from a
  checkpoint." — local `tools/server/README.md`, "Prompt cache on disk"
- **cache-disk (experimental in b13418):**
  - Prompts dropped from the RAM cache are saved to disk and survive restarts.
  - A disk entry is loaded only if at least 25% of the saved prompt matches, and the match is over `--cache-disk-min-tokens`
    (default 1024) longer than the best one in RAM.
  - A file keeps the checkpoints of the last request "and the nearest checkpoint at or before the start of the first and
    last user messages … This lets other conversations reuse the system prompt and lets you edit the last user message
    after tool calls."
  - Files are about as large as the RAM entry. "While a large state is written or read, the other requests wait."
  - Files hold the prompts in plain text.
  - — local `tools/server/README.md` lines 355–378
- **Local log, a session switch:**
  - A 41,408-token conversation sat in slot 0. The next request was picked "by LCP similarity, f_sim_best = 0.271 (>
    0.100 thold), f_keep = 0.015".
  - That request then processed all 2,280 prompt tokens, `progress` reaching 1.00 from scratch, at 389 tok/s (5.9 s).
  - 23 of 246 slot selections in 3 days had f_keep < 0.5, all with f_sim of about 0.26–0.27. That is barec's shared
    system prompt and tools, about 27% of a fresh prompt.
  - — local journal
- **Local log, within a session:**
  - Task 32759: previous release n_tokens 2,578. This request processed 2,176 tokens and ended at 5,041 with 288
    generated, so 2,577 tokens were reused, the full previous prompt plus reply.
  - Task 32873 reused 5,040 of the previous 5,041.
  - "chat template supports preserving reasoning, it is enabled by default" keeps earlier turns byte-identical.
  - — local journal
- **slot-prompt-similarity:** "how much the prompt of a request must match the prompt of a slot in order to use that slot
  (default: 0.10, 0.0 = disabled)". — local `tools/server/README.md` line 256
- **cache-reuse:** "min chunk size to attempt reusing from the cache via KV shifting … (default: 0)". — `llama-server --help`
- **Qwen4 template:** `preserve_thinking` defaults to true. With false, "reasoning survives only on and after the last user
  turn". — local `models/templates/Qwen4-35B-A3B.jinja` lines 115–177
- **Memory headroom now:** `free -g`: 54 GiB total, 40 used, 13 available, with the server loaded. — local

### Inferences
- **Keep `--reasoning-preserve` (the default).** Turning it off would rewrite earlier assistant turns at each new user
  message. On a hybrid model that forces reprocessing from the nearest checkpoint, often a large part of the conversation.
- **`-np 1` isn't needed for context**, since kv-unified already gives every slot 256K. With 4 slots, alex's tmux
  conversation, triage runs and the web UI keep separate live states and don't evict each other until all 4 are busy.
  `-np 1` would make every switch go through the RAM cache, so keeping 4 (or setting `-np 2`/`3`) is reasonable.
- **The slot-steal problem** comes from slot selection. A new barec session matches 27% of a long conversation's slot
  because of the shared system prompt, takes that slot and evicts the conversation to RAM.
  - Raising `--slot-prompt-similarity` to about 0.5 would probably send fresh sessions to an empty or least-recently-used
    slot and leave the long conversation resident.
  - The prefix gives no compute benefit anyway: as the log shows, the hybrid model reprocessed all 2,280 tokens.
  - Unverified: the exact fallback rule (LRU versus empty slot) in b13418's slot selection wasn't read.
- **Raising `--cache-ram`** from 8192 to about 12–16 GiB would hold about 5–8 long agent conversations instead of about 3.
  - Host RAM is the same pool as the iGPU's GTT. With about 13 GiB available, 16 GiB risks pressure on 256K-context
    peaks (the unit notes about 31 GiB GTT with a 69K prompt). 12 GiB is the safer step.
  - Lowering `--ctx-checkpoints` (32 × 68 MiB ≈ 2.2 GiB per slot) would shrink each cache entry and fit more
    conversations. It would also reduce where a conversation can be resumed after an edit.
- **`--cache-disk`** lets `barec --resume` of an old session and server restarts skip reprocessing.
  - Example: a 60K-token conversation at about 340 tok/s takes about 3 minutes to rebuild, against a few seconds of
    NVMe read for a file of about 1–3 GB.
  - It also stores the checkpoint at the first user message, so new barec sessions could skip the about 2.3K-token
    system prompt and tools, about 6 s each.
  - It's experimental, the files hold plain-text prompts, so they belong in a private directory such as
    `~/.cache/llama-server`, and it needs a size cap, e.g. `--cache-disk-max-size 32768`.
- **`--cache-reuse`:** leave it at 0. KV shifting can't move recurrent state, so it can't help a hybrid model. This
  follows from the hybrid-checkpoint rule above, but I found no explicit statement saying so.
- **`--swa-full`** is irrelevant: Qwen4 is hybrid recurrent plus full attention, not SWA. It would only raise memory.

### Gaps
- I didn't confirm whether RAM-cache hits happen (`prompt cache` load messages aren't logged at the current verbosity).
  Check with `-lv 4`, or the `/metrics` `llamacpp:prompt_cache_*` counters if `--metrics` is enabled.
- The b13418 slot-selection fallback when similarity is below the threshold (LRU or empty slot) wasn't verified in source.
- The full-attention KV per token, and so the exact split of a cache entry between KV and checkpoints, wasn't measured.

## Context size: does a 256K allocated context slow decode or prompt processing?

### Takeaway
No measurable effect. On the local logs decode stays at about 25–26 tok/s whether the conversation is at 2K or 40–80K
tokens. That fits a hybrid model whose recurrent layers cost the same at any length, with only a minority of
full-attention layers. A smaller `--ctx-size` would only free memory, which could then go to `--cache-ram`.

### Cited Findings
- **Local log, decode by context depth at release:**

  | Context at release | Requests | Decode | Acceptance | Mean draft length |
  |---|---|---|---|---|
  | < 8K | 123 | 25.9 tok/s | 0.66 | 2.32 |
  | 8–20K | 65 | 25.0 tok/s | 0.64 | 2.29 |
  | 20–40K | 45 | 25.2 tok/s | 0.63 | 2.27 |
  | 40–80K | 15 | 24.9 tok/s | 0.64 | 2.28 |

  — local journal, by bucket
- **Local log, recurrent state:** checkpoints are fixed-size recurrent snapshots (68 MiB, `pos_min == pos_max`), which
  shows Qwen4-35B-A3B is a hybrid recurrent/attention model in llama.cpp. Commits like "qwen35/qwen35moe" and "MTP conv
  snapshots of every recurrent model" point the same way. — local journal; local `git log`
- **Unit file:** "~31 of 46 GiB GTT with a 69K prompt in flight … prompt processing at ~340 tok/s makes it moot." —
  `/home/alex/Projects/balaur/systemd/llama-server.service`
- **Prompt processing in the logs:** 256K prompt tokens in 860 s, about 298 tok/s overall. Chunks reach 400–530 tok/s
  mid-batch; the per-request average is 310–390 tok/s on 1–2.3K-token suffixes. — local journal

### Inferences
- Shrinking the 256K allocation won't speed decode. It would return GTT/RAM; per the unit file, the 69K working point
  used about 31 GiB. That RAM is better spent on `--cache-ram`.
- Prefill time, not decode, dominates long contexts. 100K tokens from scratch is about 5 minutes, which is why avoiding
  reprocessing (previous section) matters more than the context size.

### Gaps
- There is no local sample above 80K tokens, and no controlled A/B of `--ctx-size` at equal fill.

## Reasoning and thinking controls to cut wall-clock time

### Takeaway
Thinking tokens are the biggest lever on wall-clock time per agent step. b13418 offers a server-wide
`--reasoning-budget N` (with an optional `--reasoning-budget-message`) and `--reasoning-effort`, and per request
`reasoning_effort`. The Qwen4 template accepts `xhigh`, `high` (its default), `low` and `off`. For barec's routine tool
steps, `low` per request, or a budget of about 1–2K tokens, would probably cut step time more than any speculative
setting.

### Cited Findings
- **Flags in b13418:**
  - `--reasoning-budget N`: "token budget for thinking: -1 for unrestricted, 0 for immediate end, N>0 for token budget
    (default: -1)".
  - `--reasoning-budget-message MESSAGE`: "message injected before the end-of-thinking tag when reasoning budget is exhausted".
  - `--reasoning-effort LEVEL`: "reasoning effort level given to the chat template".
  - `-rea, --reasoning [on|off|auto]`.
  - `--reasoning-preserve / --no-reasoning-preserve`.
  - — `llama-server --help` (local)
- **Template:** the Qwen4-35B-A3B template accepts `reasoning_effort` in `('xhigh', 'high', 'low', 'off')`, and with
  `enable_thinking` unset uses `'high'`. — local `models/templates/Qwen4-35B-A3B.jinja` lines 94–113
- **Per request:**
  - `chat_template_kwargs` passes values to the template, e.g. `{"enable_thinking": false}`.
  - The server reads a top-level `reasoning_effort`.
  - The Anthropic-style `thinking.budget_tokens` is mapped to `thinking_budget_tokens`.
  - — local `tools/server/README.md` line 1512; `tools/server/server-chat.cpp` lines 659–676
- **Field report (Dec 2026, Qwen4-35B-A3B):** `"reasoning_effort": "none"` turned thinking off; `"medium"` returned HTTP
  400, since the template accepts only low, high and xhigh. `chat_template_kwargs.reasoning_effort: "off"` returned HTTP
  500 at the time (PR 33760). The post gives no timing effect. — [Framework community](https://community.frame.work/t/qwen4-35b-a3b-on-strix-halo-build-thinking-switch-speed/86692)
  - Note the conflict: the b13418 template lists `off` rather than `none`. Verify against the GGUF's embedded template
    before relying on either.
- **Acceptance during long reasoning:** in the local log, long generations (about 1,000 tokens, mostly thinking) have
  lower acceptance (0.59) than short ones (0.80). — local journal

### Inferences
- At about 25 tok/s, a 1,500-token thinking block costs about 60 s per agent step. `reasoning_effort: low` for routine
  tool turns, keeping `high` for planning, would save more time than all the speculative tuning combined.
  - This belongs in barec's request parameters rather than a server-wide flag, so alex's interactive chats keep full thinking.
- A server-wide `--reasoning-budget` with a `--reasoning-budget-message` (e.g. "Time to answer.") is a blunt safety cap
  against runaway thinking. Something like 4,096 would rarely hurt quality.
- `--reasoning-preserve` costs context but protects the prefix cache (previous section); keep it on.

### Gaps
- No quality or latency measurements of Qwen4 at `low` versus `high` effort were found.
- Whether b13418 accepts `"none"` or only `"off"` for this GGUF's embedded template wasn't tested (no requests were sent).
