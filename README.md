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

| Crate | Status | What it is |
|---|---|---|
| `libreink-core` | extracted | RGB565 framebuffer model, drawing primitives, 5x7 chrome font, PNG encode/decode, ink vocabulary types (`Stroke`/`TextRun`), app identity |
| `libreink-display` | extracted | qtfb (windowed) + rm2fb (takeover) backends, per-update waveform strategy |
| `libreink-input` | extracted | raw multitouch, Wacom pen, power button (takeover mode) |
| `libreink-hershey` | extracted | Hershey single-stroke plotter fonts (sans/script/serif/Greek/math) as polylines |
| `libreink-text` | extracted | antialiased TrueType typesetting (fontdue): embedded EB Garamond + Google Sans Code |
| `libreink-page` | extracted | vector ink page model: user strokes + AI patches, darkest-wins re-render, undo/move, JSON persistence |
| `libreink-svg` | extracted | agent SVG → pen strokes in page coordinates (shapes, paths, hatched fills, plotter or typeset text) |
| `libreink-pi` | planned | transport for driving a headless [pi](https://github.com/badlogic/pi-mono) agent from an app |

Design notes and the extraction roadmap live in the source apps' repository
for now.

## Status

Early extraction in progress. APIs will churn until the consuming apps are
fully migrated; nothing is published to crates.io yet.

## License

MIT OR Apache-2.0, at your option.
