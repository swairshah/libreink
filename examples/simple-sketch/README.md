# Libreink simple sketch

A deliberately small reMarkable 2 application built with libreink. It draws a
header and canvas, accepts Marker or finger strokes, batches fast ink updates,
and clears the page when **CLEAR** is tapped.

The application uses:

- `libreink-core`: framebuffer dimensions, colors, shapes, and bitmap text;
- `libreink-display`: AppLoad/qtfb display setup, touch events, and the `Ink`
  and `Text` e-ink waveform intents;
- `libreink-input`: DIRECT Wacom pen reads from /dev/input — hardware-rate,
  ~1 ms frames. AppLoad's forwarded pen events go through xochitl's Qt loop
  and arrive in ~50 ms bursts during refreshes, so they are only the
  fallback for hosts without a digitizer.

Everything device-specific stays in those crates; `src/main.rs` is just the UI
and its event loop.

## Requirements

- reMarkable 2 running the [Xovi](https://github.com/asivery/rM-xovi-extensions)
  and [AppLoad](https://github.com/asivery/rm-appload) stack;
- Rust with the static ARMv7 target installed;
- SSH access to the tablet.

```sh
rustup target add armv7-unknown-linux-musleabihf
```

## Build

From this directory:

```sh
make
```

The example's `.cargo/config.toml` selects the reMarkable-compatible target and
`rust-lld`. The resulting binary is static, so no Rust runtime or shared
libraries need to be installed on the tablet.

## Deploy

Connect the tablet over USB, then run:

```sh
make deploy
```

The default SSH destination is `root@10.11.99.1`. For Wi-Fi or another address:

```sh
make deploy HOST=root@192.168.1.20
```

Open AppLoad on the tablet and tap **Libreink Sketch**. If a first-time install
does not appear immediately, run `make restart-ui` once.

Useful commands:

```sh
make log                         # follow app logs
make kill                        # stop a running copy
make uninstall                   # remove the app
make restart-ui                  # reload Xovi/AppLoad
```

## Read the code

Start with [`src/main.rs`](src/main.rs). The important libreink calls are:

1. `Display::open(APP)` maps the qtfb framebuffer and opens its event socket.
2. `Framebuffer` methods draw the initial UI and each stroke.
3. `Display::update(..., Wave::Ink)` pushes small stroke regions quickly.
4. `Display::update(..., Wave::Text)` repaints the cleared canvas cleanly.
5. `Display::try_next_event()` yields normalized touch and pen events.
