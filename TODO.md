# TODO

## Crates

- **libreink-pi context management** — long sessions accumulate page-image
  snapshots (tens of MB); compact or drop stale images so old sessions
  stop taxing every turn. The biggest lever on perceived agent
  responsiveness (see the crate README's "Known frontier").
- **pi extension helper (TypeScript)** — the three apps' canvas.ts files
  are near-copies; extract the socket-call + tool-registration boilerplate.

## Testing

- Golden-image harness for libreink-svg: fixture SVG → strokes → stamp to
  an in-memory framebuffer → own PNG encoder → compare checked-in goldens
  (write actual + diff on mismatch). Build the fixture corpus from real
  agent traces: math, code blocks, mixed fonts, underlines, arrows, fills,
  odd viewBoxes. The geometry-invariant tests in `libreink-svg/tests`
  are the always-on layer under this.
- Protocol conformance tests: in-test fake servers for the rm2fb wire
  format (32-byte update struct + ack byte) and qtfb (SEQPACKET + shm);
  assert exact byte sequences.
- A small `libreink-demo` on-device exerciser: waveform gallery page
  (DU / GL16 / partial GC16 / GC16-full side by side), input echo,
  svg render of a fixture — for what no simulator can show.

## Before publishing to crates.io

- License review of the qtfb client: it was written against the protocol
  of rm-appload's GPL-3.0 reference clients. Wire formats aren't
  copyrightable and this is an independent implementation, but give it a
  deliberate pass (or ask asivery) before `libreink-display` ships.
- All `libreink-*` names verified free (2026-07-11). Publish order must
  follow the dependency graph: core → hershey/text → input/display →
  page → svg.

## Nice to have

- Migrate the three source apps onto the new harness pieces
  (`shutdown_flag`, `InkFlush`, `InputHub`) — they still hand-roll all
  three; the hub was designed to compose with their extra fds.

- `kb.rs` (on-screen keyboard input) into libreink-input.
- Caller-suppliable fonts in libreink-text (the three embedded OFL faces
  become defaults, not the only option).
- Battery/charging status module (the one libremarkable feature worth
  mirroring).
