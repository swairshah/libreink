# libreink-pi

The runtime that puts an LLM agent *inside* an e-ink app — and the set of
opinions that make that feel right.

This is the component that decides how agent-driven applications feel on
the tablet. The crates below it make pixels fast; this one makes a slow,
occasionally brilliant companion coexist with a 1 ms pen without ever
getting in its way.

## The architecture

Three processes, two channels, one loop:

```
┌─────────────────────┐  stdin: JSONL prompts (page image + measured layout)
│  your app (Rust)    │ ────────────────────────────────────────────┐
│  owns: page model,  │                                             ▼
│  panel, pen, pause  │                                  ┌────────────────────┐
│  detection          │ ◀──────────────────────────────  │  pi (node,         │
│                     │  stdout: JSONL events            │  headless agent)   │
│                     │  (start/deltas/tool notices/end) │                    │
│  ┌───────────────┐  │                                  │  ┌──────────────┐  │
│  │ ipc::IpcServer│ ◀───── unix socket, one JSON ────── │  │ extension.ts │  │
│  │ (tool socket) │  │     line per request/response    │  │ (your tools) │  │
│  └───────────────┘  │                                  │  └──────────────┘  │
└─────────────────────┘                                  └────────────────────┘
```

- **Downstream** (`Pi::send_image_message`): when *the app* decides the
  user has paused, it sends one prompt — the page as a grayscale PNG plus
  a text message the app composes (page number, measured ink layout, its
  own rules). The agent never polls; the app owns the rhythm.
- **Upstream** (`Pi::drain` → `PiEvent`): pi's stdout is a JSONL event
  stream, deliberately distilled to five coarse events — `Start`, `End`,
  `Delta` (text, for the log), `Notice` (one-liners: tool runs, retries,
  errors), `Died`. Enough to drive status chrome ("pi is thinking…"),
  nothing more.
- **The loop closes through the tool socket** (`ipc::IpcServer`): the
  app's TypeScript extension runs inside pi's node process and exposes the
  app's tools (draw, erase, view, …). When the model calls one, the
  extension connects back to the app over a unix socket — one JSON object
  per line, request/response. The app executes the command against its
  own page model and answers.

One pi child lives for the app's whole life. A fixed session directory
plus `--continue` makes the entire app a single conversation that
survives restarts.

## The opinions

These are the decisions that shape how an agent feels on paper. The crate
enforces the first four; the rest are conventions it is built to serve.

**1. The agent does not chat — it draws.**
Text output is demoted to log lines (`PiEvent::Delta` is logged, never
rendered). The agent's only voice is the same medium the user is using:
ink on the page, placed by calling tools. This one decision is why the
apps read as a companion *inside* the notebook rather than a chatbot
bolted onto it. If you want a transcript UI, this is the wrong crate.

**2. Every mark goes through the app, never around it.**
The extension cannot touch the framebuffer; tools come back over the
socket and the app executes them against its page model. So the agent's
ink is a first-class page object — erasable as a unit, undoable, animated
in through the same stamping pipeline as the pen, persisted like
everything else. The agent gets no side channel to the screen.

**3. The pen never waits for the model.**
Everything here is nonblocking and polled from the same loop as the pen:
pi's stdout (`Pi::raw_fd`), the tool socket (fd per connection), a
best-effort bounded reply write. A wedged agent, a slow model, a dead
child — none of it can stall a stroke. Latency asymmetry is the design
center: the pen is ~1 ms, the agent is seconds; they must never meet.

**4. Headless means never wedge.**
There is no keyboard. Extension UI requests (select/confirm/input) are
auto-dismissed with `cancelled: true` and surfaced as a `Notice`; a
watchdog can `kill()` a stuck child and respawn — `--continue` makes the
respawn seamless. The failure mode of every path is "log a line and keep
inking", never "modal dialog on paper".

**5. The user trains the agent by writing to it.**
The standing-instructions file (AGENT.md): seeded by the app on first
launch (`standing_instructions()`), *maintained by the agent itself* from
the user's handwritten feedback, reloaded into the prompt every launch.
The app's prompt tells the agent this file is its memory of how the user
wants it to behave. Feedback loops through paper, not settings screens.

**6. Personality is app policy — this crate refuses to own it.**
`PiConfig` takes a fully-composed system prompt, a session dir, a name.
What the agent is, when it should stay silent, what its tools mean, how
pauses are detected, what the pause message says — all of that lives in
the app. The transport stays generic so each app can feel completely
different on the same plumbing.

## What the app supplies

- **A system prompt** — the personality, the tool contract, the rules of
  restraint ("most pauses need nothing; `pass` is the default").
- **A TypeScript extension** (`{PREFIX}_EXT`, colon-separated `-e` list)
  registering the app's tools; it reads the socket path from
  `{PREFIX}_SOCK`.
- **Pause detection and the pause message** — when to prompt, and the
  measured facts (ink rows, free bands, matched font size) that turn
  placement into arithmetic instead of a vision problem.
- **Command semantics** on the tool socket: the crate parses lines into
  JSON and carries replies; what `draw` means is the app's business.

Env knobs, all per-app via `AppId`: `{PREFIX}_PI_BIN` (binary override —
preview harnesses point it at a fake), `{PREFIX}_EXT`, `{PREFIX}_SOCK`.

## Where the feel gets decided — a map

| Quality the user feels | Mechanism | Lives in |
|---|---|---|
| "it writes on my page, in my world" | tools → socket → page model | crate (route) + app (semantics) |
| "it knows when to shut up" | prompt restraint rules + pause heuristics | app |
| "ink never lags while it thinks" | nonblocking fds, same poll loop as the pen | crate |
| "it remembers me" | fixed session dir + `--continue` | crate |
| "I can correct it in handwriting" | AGENT.md, agent-maintained | crate (bootstrap) + app (prompt) |
| "it never locks up my tablet" | auto-dismissed dialogs, kill + respawn | crate |
| "responses feel considered, not chatty" | text demoted to log; only tools act | crate |

## Known frontier

Long-lived sessions accumulate page-image snapshots; a months-old session
reaches tens of MB and every turn pays for it (slow prompts, cache
misses). Context management — compacting or dropping stale page images —
is the next real design problem for this crate, and probably the one with
the biggest impact on perceived responsiveness. Until then: archiving the
session JSONL resets the conversation (AGENT.md preserves the learned
preferences).
