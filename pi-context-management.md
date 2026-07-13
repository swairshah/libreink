  Design proposal: the shared context compressor

  What Paper's version actually is (30 seconds)

  Three compounding mechanisms in one 320-line extension, all hanging off pi's context hook:

  1. Transcribe-behind — right after each answer, a fork call re-sends the exact request prefix pi just sent
  (byte-identical → near-total provider cache hit) plus "transcribe the handwriting on that page." The chat
  context helps decipher the ink. Results persist to a JSON store keyed by image hash.
  2. Dedup-by-page — on every LLM call, older views of a page collapse to one-line labeled pointers; only the
  latest view of each page keeps content; only the newest KEEP images stay images, the rest swap to their
  transcriptions.
  3. recall_page — compression is non-destructive: originals stay in the session JSONL, and the agent can pull any
  page's full image back on demand. Forgetting with a way back.

  The coupling audit — what's Paper-specific

  Surprisingly little:

  Piece: parsePage regexes (page N of, leading "title", Extracted text: snippet)
  Coupling: the pause-message shape
  Verdict: Already a de-facto contract: reader uses the identical "title" — page N of M shape (Paper inherited
  it),
    notebook says Notebook page N of M (…) which the regexes handle (no title → empty, snippet falls back to the
    message head)
  ────────────────────────────────────────
  Piece: Store path ~/.local/share/alt-ui/transcriptions.json
  Coupling: app data dir
  Verdict: env-configurable already (PAPER_TRANSCRIBE_STORE) — just needs a neutral name
  ────────────────────────────────────────
  Piece: Prompt wording ("printed text is already known")
  Coupling: reader/Paper flavored
  Verdict: harmless for notebook (whose pages have no print), but worth one neutral sentence
  ────────────────────────────────────────
  Piece: Everything else — hashing, store, fork-with-cached-prefix, dedup, sweep, recall_page, backfill
  Coupling: none
  Verdict: generic as-is

  And a bonus finding: the file exists in three places already (context-management/extensions/transcribe.ts, the
  "keep in sync" device copy in alt-ui/ext/, plus the deployed copy) — the exact disease the libreink extraction
  cures.

  The design

  One file, libreink/ext/transcribe.ts, env-configured, zero per-app forks.

  - Location: the libreink repo grows an ext/ directory — the TypeScript sibling of crates/ — holding
  transcribe.ts (and eventually metrics.ts, and a shared sock.ts helper for the canvas extensions). It ships with
  the library because it implements a libreink-pi opinion (the session-bloat "known frontier" from the crate
  README).
  - Configuration by env, not by import: LIBREINK_TRANSCRIBE_STORE (per-app path, set in each takeover.sh), and
  the existing neutral knobs (PI_TRANSCRIBE_MODE, PI_KEEP_IMAGES, PI_TRANSCRIBE_BACKFILL, model override). One
  identical file serves all three apps — no wrapper, no imports, no sync problem. Apps' Makefiles deploy it
  straight from ../../libreink/ext/, and the two stale copies die.
  - The message contract gets written down instead of guessed: libreink-pi's README (the design charter) gains a
  short "page-pause message contract" section — a page message contains page N of M; MAY lead with a quoted doc
  title; MAY include an Extracted text: block for the snippet. All three apps already conform; the contract makes
  it load-bearing on purpose rather than by luck. This is deliberately prose convention, not a structured marker —
  changing the pause messages would perturb prompts that are working, for zero user-visible gain.
  - Wiring: notebook and reader takeover.sh add the file to {PREFIX}_EXT (their -e handling already supports colon
  lists since the pi extraction) and set the store env. Paper's takeover.sh re-points at the shared file.
  recall_page joins notebook/reader's toolset automatically — their prompts get one sentence telling them it
  exists.

  Per-app notes

  - Notebook is the big winner even before transcription: its 47 MB is dominated by repeated views of the same
  evolving pages, which dedup-by-page collapses with no model calls at all. Transcription then handles the tail.
  Mode stays ink (its pages are pure handwriting; the "printed text" clause is vacuous there — I'd neutralize that
  one sentence).
  - Reader: message shape already identical to Paper's; works unmodified.
  - Paper: no behavior change — same file, new source of truth.

  Verification (no faith required)

  1. Offline replay first: your context-management sandbox is the test bed — run the generalized file against the
  real exported notebook trajectory (the 47 MB one) with observe.ts and read the before/after payload report. This
  is the golden-image philosophy applied to context.
  2. On-device: enable paper-metrics.ts-style telemetry on notebook for a day; the per-turn payload numbers either
  drop from ~megabytes to ~hundreds of KB or the design failed loudly.
  3. The three-minute zeta-drawing turn becomes the benchmark anecdote: same ask, after.

  Your four decisions

  1. Old sessions: backfill or fresh start? Backfill = ~50 model calls per app once (PI_TRANSCRIBE_BACKFILL=1),
  keeps the agent's memory; fresh session = free and instant, loses conversation history (AGENT.md survives). My
  lean: backfill notebook (its history has value), fresh-start reader.
  2. KEEP (images kept as images) — Paper runs 1. On a bigger prompt-cache budget, 2–3 keeps the last couple of
  pages visually inspectable without recall calls. My lean: stay at 1 everywhere; recall_page covers the rest.
  3. Transcription model — currently the session model (same subscription, rides its auth). A cheaper vision model
  via PI_TRANSCRIBE_MODEL only matters on per-token billing. My lean: leave as-is.
  4. Scope of this round — just transcribe.ts, or also generalize metrics.ts (its context listener is what proves
  the win on-device — I lean include it, it's 114 lines and pure measurement) and the sock.ts canvas helper (I
  lean defer; canvas tools genuinely differ per app).

  If the design holds, implementation order: move + generalize the file → sandbox replay on the notebook
  trajectory → wire nb/rd launch scripts → deploy → metrics for a day.
