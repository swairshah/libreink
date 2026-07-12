# libreink

Rust crates for building native reMarkable 2 applications — the shared
foundation extracted from the [Paper](https://github.com/swairshah) family of
apps (a pixel-faithful xochitl replacement, an AI notebook, and a PDF reader).

Where [libremarkable](https://github.com/canselcik/libremarkable) targets the
rM1-era mxcfb interface, libreink is built for the modern stack: reMarkable
OS 3.20+, [AppLoad](https://github.com/asivery/rm-appload)/qtfb windowed apps,
and full-takeover apps talking to
[timower's rm2fb server](https://github.com/timower/rM2-stuff) natively —
with per-update waveform control (DU ink, partial GC16 page turns, full GL16
print rendering).

## Crates

| Crate | What it is |
|---|---|
| `libreink-core` | RGB565 framebuffer model, drawing primitives, 5x7 chrome font, PNG encode/decode, ink vocabulary types (`Stroke`/`TextRun`), app identity |
| `libreink-display` | qtfb (windowed) + rm2fb (takeover) backends, per-update waveform strategy |
| `libreink-input` | raw multitouch, Wacom pen, power button (takeover mode) |
| `libreink-hershey` | Hershey single-stroke plotter fonts (sans/script/serif/Greek/math) as polylines |
| `libreink-text` | antialiased TrueType typesetting (fontdue): embedded EB Garamond + Google Sans Code |
| `libreink-page` | vector ink page model: user strokes + AI patches, darkest-wins re-render, undo/move, JSON persistence |
| `libreink-svg` | agent SVG → pen strokes in page coordinates (shapes, paths, hatched fills, plotter or typeset text) |

What's next lives in [TODO.md](TODO.md).

## Status

Extracted from three shipping apps and verified against them (their QEMU
preview harnesses and on-device). APIs may still churn; nothing is
published to crates.io yet.

## License

MIT.
