# Plan — where this is going

*(working note, 2026-07-13 — the "don't lose the thread" doc for this week's
collaboration; update as things land, delete sections when they're done)*

## The idea

Two tracks, deliberately separate, meeting in the middle:

**Track A — components.** Reusable pieces (Rust crates + TypeScript pi
extensions) for building rich, native-feeling apps where a person and a
language model share an e-ink surface. The library work so far (8 crates,
harness, golden tests) is the foundation; the next components are the
*interaction* pieces — toolbars, gesture vocabulary, agent-output rendering.

**Track B — interaction research.** The soft questions the components exist
to serve: the right prompts, the right context strategy, the right
interaction patterns, the right ways for the model to take input and produce
output on the tablet. This is empirical work — try it on-device, feel it,
measure it.

They meet in **libreink-pi + `ext/`** — the layer that decides how
LLM-driven apps *feel* (see `crates/libreink-pi/README.md`, the design
charter). That's where the strongest opinions belong.

## Current state (as of 2026-07-13)

- 8 crates extracted, all three apps migrated, CI green, wire-format +
  golden-pixel tests pinned. `examples/simple-sketch` deployed and fast.
- **In progress (uncommitted): `libreink-core/src/toolbar.rs`** — EdgeToolbar,
  the stock-style folding edge strip (Spark/Eye/Refresh/… icons, pure stroke
  geometry). First of the Track-A interaction components. Seed of a
  sketchbook app.
- **Designed, awaiting decisions: the shared context compressor** — see
  `pi-context-management.md` (generalize Paper's `paper-transcribe.ts` into
  `libreink/ext/transcribe.ts` for notebook/reader). Four open decisions at
  the bottom of that doc: backfill vs fresh sessions, KEEP count,
  transcription model, whether metrics.ts rides along.
- Crate-level backlog lives in `TODO.md` (harness adoption by the apps,
  kb.rs, battery, fonts, crates.io publishing gates) — not repeated here.

## This week

1. **EdgeToolbar** — finish, preview-screenshot it in the harness, commit.
   Decide: does it live in core (current) or a new `libreink-ui`? (core is
   fine until a second widget exists.)
2. **Sketchbook example** — a second `examples/` app: blank canvas +
   EdgeToolbar + pi. This becomes the Track-B playground: cheap to gut and
   rewire, no data to protect, deployable in minutes. Build it on the new
   harness pieces (InputHub / shutdown_flag / InkFlush) so it doubles as
   their first real adopter.
3. **Context compressor** — answer the four decisions in
   `pi-context-management.md`, then: move + generalize the file → offline
   replay against the real 47 MB notebook trajectory (context-management
   sandbox) → wire notebook/reader takeover.sh → deploy → metrics for a day.
4. **Read the numbers** — per-turn payload sizes and turn latency
   before/after; the 3-minute notebook turn is the benchmark anecdote.

## Track B — the research questions (collect answers in the sketchbook)

- **Invocation**: when should the model act — pause-trigger (current),
  explicit gesture (Spark button), always-watching (Eye toggle)? What does
  each feel like for sketching vs reading vs note-taking?
- **Output vocabulary**: ink patches (Hershey/script), typeset runs
  (Garamond), underlines, margin notes, inserted pages — what's missing?
  (Erasing/revising its own output? Pointing? Animating attention?)
- **Context strategy**: what does the model actually need to see — current
  page, page history, transcriptions? The compressor is the mechanism; the
  *policy* (KEEP, mode, what the standing instructions say about memory) is
  the research.
- **Prompt shape**: AGENT.md standing instructions + pause-message contract
  (documented in libreink-pi README once the compressor lands). What phrasing
  makes the model bold vs timid on someone's page?
- **Latency shaping**: perceived responsiveness — working-dot conventions,
  streaming partial ink, what's worth pre-computing.

Findings that survive should crystallize as: crate code (Track A), README
opinions (libreink-pi charter), or standing-instruction text — not stay in
chat logs.

## Working agreements (for any agent picking this up)

- Ask before committing. Verify via the preview harness (`make preview`)
  before device deploys; goldens re-bless with `LIBREINK_BLESS=1`.
- Device: `root@192.168.1.2`, auto-sleeps — ask the user to wake it.
- `website/` is the user's own dir — never touch or commit it.
- The living migration/design log for the app monorepo is
  `~/work/projects/Remarkable/CRATES_PLAN.md`.
