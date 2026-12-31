# libreink

**Ink that keeps up with the pen — Rust crates for writing your own native
reMarkable 2 apps.**

The reMarkable 2 is the best writing surface ever put on a computer, and it
ships with exactly one app. libreink is the stack for writing the others:
Rust crates that take you from a raw framebuffer to a finished native app —
the pen read straight from the digitizer at ~1 ms instead of forwarded in
~50 ms bursts, e-ink waveforms chosen per update, text set in real
typefaces or drawn in plotter strokes, and an agent layer that lets an AI
write back on the page in animated ink.

None of it is speculative. These crates were extracted from a family of
shipping apps, so every API exists because an app needed it — and every
latency claim was measured on glass, not guessed.

Start with the **[GUIDE](GUIDE.md)** and the `simple-sketch` example — a
complete two-mode app in ~170 lines. MIT.

## The apps it comes from

The fastest way to see what these crates can do is what they have already
done:

- **Papier** — a pixel-faithful replacement of the stock UI: home grid,
  notebooks, books — with an AI co-writer resident in every page.
- **notebook** — a paper notebook that writes back. Pause the pen and a
  background agent answers on the page — single-stroke plotter text,
  sketches, arrows — animated in like a ghost hand. It can erase and revise
  its own ink; it can never touch yours.
- **reader** — a PDF reader with a resident reading companion: it reads
  along, underlines printed phrases exactly under the words, and leaves
  margin notes sized to the measured margins.

Every behavior in that list — the takeover launch chain, the vector patch
model, the ghost-hand animation, the 16-gray text — lives in these crates,
not in the apps.

## Why homebrew drawing apps feel laggy — and yours won't

It is almost never the drawing code. It is the compositor sitting between
your pixels and the panel, plus pen events queuing behind your own screen
updates. A libreink app runs in one of two modes — and your launcher, not
your code, decides which:

| | Windowed (AppLoad/qtfb) | Takeover (rm2fb) |
|---|---|---|
| xochitl | keeps running; you are a window inside it | **stopped**; you own the panel |
| pixel path | your shm → xochitl's Qt scene → its e-ink backend | your shm *is* the framebuffer the engine scans out |
| update latency | bounded by xochitl's event loop, which stalls during refreshes | one 32-byte socket write + ack, straight to the EPDC |
| waveform control | a sticky global mode | chosen **per update** — DU ink, GL16 text, GC16 page turns |
| pen input | forwarded by xochitl in ~50 ms bursts | read from `/dev/input` yourself at ~1 ms |
| good for | previews, simulators, casual tools | anything where ink must feel like a pen |

Takeover mode removes both bottlenecks, and it is what the apps these
crates come from run in. `Display::open()` picks the right backend
automatically — write your app once, package it for the mode you want.

## Paper that writes back

The part no other e-ink stack has: libreink treats an AI agent as a second
pen. `libreink-page` keeps the page as vectors — your strokes plus the
agent's id-tracked patches — so the agent can erase and revise its own ink
while yours re-renders intact underneath. `libreink-svg` turns the SVG an
agent naturally produces into pen strokes in page coordinates.
`libreink-hershey` makes that ink animate in stroke by stroke, like a hand
you can watch. And `libreink-pi` runs the agent itself — spawn a headless
[pi](https://github.com/badlogic/pi-mono), speak its JSONL protocol, hand
it tools over a unix socket.

If you have wanted to build an AI device that is actually paper — not
another gadget with a speaker — this is the missing infrastructure.

## The crates

| Crate | What it is |
|---|---|
| `libreink-core` | RGB565 framebuffer model, drawing primitives, 5×7 chrome font, PNG encode/decode, ink vocabulary types (`Stroke`/`TextRun`), app identity |
| `libreink-display` | qtfb (windowed) + rm2fb (takeover) backends behind one `Display`, per-update waveform strategy |
| `libreink-input` | raw multitouch, Wacom pen with pressure and the eraser end, palm-rejection guard, power button + suspend helpers |
| `libreink-hershey` | Hershey single-stroke plotter fonts (sans/script/serif/Greek/math) as polylines — text that animates and erases like pen strokes |
| `libreink-text` | antialiased TrueType typesetting (fontdue): embedded EB Garamond + Google Sans Code, glyph cache, grey-level blending |
| `libreink-page` | vector ink page model: user strokes + AI patches, darkest-wins re-render from vectors, undo/move, JSON persistence |
| `libreink-svg` | agent SVG → pen strokes in page coordinates: shapes, paths, hatched fills, plotter or typeset text, any viewBox remapped onto the page |
| `libreink-app` | the session layer: one input hub for both runtime modes — pen, touch, palm guard, quit gesture — composable into your own poll loop |
| `libreink-pi` | drive a headless pi agent: spawn + JSONL protocol, and the unix tool socket its extensions call back on ([design notes](crates/libreink-pi/README.md)) |

Everything sits on `core`; `svg` pulls `hershey` + `text` + the vocabulary
types; `display`/`input`/`page` are independent of each other; `app` sits
above `input` + `display`. The crates above `core` have no device
dependencies, so `cargo test` runs their suites on your laptop.

## What an app looks like

The skeleton every libreink app shares — this is the `simple-sketch`
example, abridged:

```rust
let (display, mut fb) = Display::open(APP)?;   // windowed OR takeover, decided at launch
let mut hub = InputHub::open(APP, &display);   // pen, touch, palm guard, quit gesture
let mut flush = InkFlush::new(Duration::from_millis(8));

while !stop.load(Ordering::Relaxed) {
    let mut fds = hub.pollfds(&display);
    libc::poll(fds.as_mut_ptr(), fds.len() as _, flush.poll_timeout_ms());

    hub.drain(&display, |ev| match ev {
        InputEvent::Pen { phase, x, y, .. } => /* stamp; flush.mark(rect) */
        InputEvent::Touch { phase, x, y }   => /* chrome taps, palm-filtered */
        InputEvent::Quit                    => /* five fingers on the glass */
        _ => {}
    });

    if let Some(r) = flush.take_due() {
        display.update(r.x0, r.y0, r.w(), r.h(), Wave::Ink);
    }
}
```

Three rules of thumb baked into that shape: stamp pixels immediately but
flush panel updates on a clock (one update per pen frame would queue and
lag); read the pen directly even in windowed mode (the digitizer streams at
hardware rate with pressure — AppLoad's forwarded events don't); and in
takeover, remember you *are* the window system — nobody else forwards
input or handles the power button.

> **Only the pen inks.** The convention all libreink apps follow, and the
> reason a resting palm never scribbles in them: the pen draws, fingers
> never do. Fingers scroll, tap chrome, and gesture. Five fingers on the
> glass at once means quit. No heuristic fully solves palm rejection; this
> policy simply removes the problem.

## Getting started

```sh
rustup target add armv7-unknown-linux-musleabihf   # static ARMv7, no device libs
git clone https://github.com/swairshah/libreink
cd libreink && cargo test                          # host-side suites
cd examples/simple-sketch
make deploy HOST=root@<tablet-ip>                  # build + install over ssh
```

Then tap **Libreink Sketch** in AppLoad on the tablet. The example is the
intended template: a complete two-mode app — direct pen input with palm
rejection, dirty-rect ink batching, raw touch and the five-finger exit, the
full takeover launch chain — in ~170 lines of commented Rust and two shell
scripts. Copy it and start deleting.

You'll want a reMarkable 2 on OS 3.20+ with the
[Xovi](https://github.com/asivery/rM-xovi-extensions) +
[AppLoad](https://github.com/asivery/rm-appload) stack and ssh access. The
[GUIDE](GUIDE.md) covers the launch chain, waveforms, and the deploy layout
in detail — read it before writing your first app.

## How this relates to libremarkable

[libremarkable](https://github.com/canselcik/libremarkable) is the
established framework, built rM1-first around the mxcfb ioctl interface; on
the rM2 it runs through a compatibility shim. libreink is rM2-native for
the modern OS: it speaks the rm2fb server's own protocol — which is what
buys per-update waveform choice and the temperature-pinned page turns —
knows about AppLoad windowed apps, and adds the layers above the
framebuffer: plotter fonts, typeset text, the ink page model, and
SVG-to-strokes for AI agents. If you target the rM1, use libremarkable; if
you target the rM2 on current firmware, start here.

## Status

Extracted from three shipping apps and verified against them, with QEMU
preview harnesses and on-device testing. APIs may still churn; nothing is
published to crates.io yet, so pin a git rev. What's next lives in
[TODO.md](TODO.md) — and if you build something on these crates,
[say so](https://github.com/swairshah/libreink/issues): the roadmap follows
real apps.

## License

MIT.
