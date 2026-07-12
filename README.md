# libreink

Rust crates for building native reMarkable 2 applications — from the
framebuffer up: e-ink waveform control, hardware-rate pen input, plotter and
typeset text, a vector ink page model, and a renderer that turns an AI
agent's SVG into pen strokes.

Everything here was extracted from the [Paper](https://github.com/swairshah)
family of shipping apps (a pixel-faithful xochitl replacement, an AI
notebook, and a PDF reader), so the APIs are shaped by real use and the
latency claims are measured on glass, not guessed.

## Crates

| Crate | What it is |
|---|---|
| `libreink-core` | RGB565 framebuffer model, drawing primitives, 5x7 chrome font, PNG encode/decode, ink vocabulary types (`Stroke`/`TextRun`), app identity |
| `libreink-display` | qtfb (windowed) + rm2fb (takeover) backends behind one `Display`, per-update waveform strategy |
| `libreink-input` | raw multitouch, Wacom pen (pressure, eraser end), palm-rejection guard, power button + suspend helpers |
| `libreink-hershey` | Hershey single-stroke plotter fonts (sans/script/serif/Greek/math) as polylines — text that animates and erases like pen strokes |
| `libreink-text` | antialiased TrueType typesetting (fontdue): embedded EB Garamond + Google Sans Code, glyph cache, grey-level blending |
| `libreink-page` | vector ink page model: user strokes + AI patches, darkest-wins re-render from vectors, undo/move, JSON persistence |
| `libreink-svg` | agent SVG → pen strokes in page coordinates: shapes, paths, hatched fills, plotter or typeset text, any viewBox remapped onto the page |
| `libreink-app` | the session layer: one input hub for both runtime modes — pen, touch, palm guard, quit gesture — composable into your own poll loop |
| `libreink-pi` | drive a headless [pi](https://github.com/badlogic/pi-mono) agent: spawn/JSONL protocol + the unix tool socket its extensions call back on ([design notes](crates/libreink-pi/README.md)) |

Dependency shape: everything sits on `core`; `svg` pulls `hershey` + `text`
+ the vocabulary types; `display`/`input`/`page` are independent of each
other; `app` sits above `input` + `display` (the one place both sides of
the house meet). The crates above `core` have no device dependencies — `cargo test`
runs their suites on your laptop.

What's next lives in [TODO.md](TODO.md).

## Building an app

reMarkable apps built on these crates run in one of two modes: **windowed**
inside the stock UI, or **takeover** — xochitl stopped, your shared memory
scanned out by the e-ink engine directly — which is where pen-class ink
latency comes from. The launcher, not your code, decides the mode; the
same binary serves both. **[GUIDE.md](GUIDE.md)** explains the
architecture, the launch chain, and the input conventions —
read it before writing your first app.

## Getting started

```sh
rustup target add armv7-unknown-linux-musleabihf   # static ARMv7, no device libs needed
git clone https://github.com/swairshah/libreink
cd libreink && cargo test                          # host-side suites
cd examples/simple-sketch
make deploy HOST=root@<tablet-ip>                  # build + install over ssh
```

Then tap **Libreink Sketch** in AppLoad on the tablet. The example is the
intended template: a complete two-mode app — direct pen input with palm
rejection, dirty-rect ink batching, raw touch + five-finger exit in
takeover, and the full launch chain — in ~170 lines of commented Rust and
two shell scripts. Copy it and start deleting.

## How this relates to libremarkable

[libremarkable](https://github.com/canselcik/libremarkable) is the
established framework, built rM1-first around the mxcfb ioctl interface;
on the rM2 it runs through a compatibility shim. libreink is rM2-native
for the modern OS: it speaks the rm2fb server's own protocol (which is
what buys per-update waveform choice and the temperature-pinned page
turns), knows about AppLoad/qtfb windowed apps, and adds the layers above
the framebuffer — plotter fonts, typeset text, the ink page model, and
SVG-to-strokes for AI agents. If you target the rM1, use libremarkable;
if you target the rM2 on current firmware, start here.

## Status

Extracted from three shipping apps and verified against them (QEMU preview
harnesses + on-device). APIs may still churn; nothing is published to
crates.io yet.

## License

MIT.
