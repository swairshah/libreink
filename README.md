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
| `libreink-core` | extracted | RGB565 framebuffer model, drawing primitives, 5x7 chrome font, dependency-free PNG encode/decode |
| `libreink-display` | planned | qtfb (windowed) + rm2fb (takeover) backends, waveform strategy |
| `libreink-input` | planned | raw multitouch, Wacom pen, power button (takeover mode) |
| `libreink-hershey` | planned | Hershey single-stroke plotter fonts as polylines |
| `libreink-text` | planned | antialiased TrueType typesetting (fontdue), glyph cache |
| `libreink-page` | planned | vector ink page model: strokes, AI patches, JSON persistence |
| `libreink-svg` | planned | SVG → pen strokes in page coordinates (math, code, text) |
| `libreink-pi` | planned | transport for driving a headless [pi](https://github.com/badlogic/pi-mono) agent from an app |

Design notes and the extraction roadmap live in the source apps' repository
for now.

## Status

Early extraction in progress. APIs will churn until the consuming apps are
fully migrated; nothing is published to crates.io yet.

## License

MIT OR Apache-2.0, at your option.
