# Building a native reMarkable app with libreink

This is the assembly manual: how the pieces in this repo become an app with
pen-class ink latency on a reMarkable 2. The library reference lives in the
crate docs; [`examples/simple-sketch`](examples/simple-sketch) is the
working template for everything described here — copy it and start
deleting.

## The one thing to understand first

A reMarkable app built with these crates runs in one of **two modes**, and
**your code does not choose between them — your launcher does**. The same
binary, the same `Display::open()`, the same `display.update(...)` calls
behave completely differently depending on how the process was started:

|  | **Windowed** (AppLoad/qtfb) | **Takeover** (rm2fb) |
|---|---|---|
| xochitl | keeps running; you are a window inside it | **stopped**; you own the panel |
| how it's selected | launcher sets `QTFB_KEY` | no `QTFB_KEY`, an rm2fb server is running |
| pixel path | your shm → xochitl's Qt scene → its e-ink backend | your shm **is** the framebuffer the engine scans out |
| update latency | bounded by xochitl's event loop, which *stalls during refreshes* | one 32-byte socket write + ack, straight to the EPDC |
| waveform control | a sticky global mode | **chosen per update** (DU ink / GL16 text / GC16 page turns) |
| input | forwarded over the qtfb socket by xochitl (pen arrives in ~50 ms bursts) | you read `/dev/input` yourself at hardware rate (~1 ms) |
| good for | previews, simulators, casual tools | anything where ink must feel like a pen |

If you have ever wondered why homebrew drawing apps feel laggy next to the
stock notebook: it is almost never the drawing code. It is the compositor
sitting between the pixels and the panel, plus pen events queuing behind
your own screen updates. Takeover mode removes both, and it is what the
apps these crates come from run in.

`Display::open(app)` picks the right backend automatically; write your app
once and package it for the mode you want (see the launch chain below).

## Anatomy of an app

The skeleton every libreink app shares — this is simple-sketch, abridged:

```rust
const APP: AppId = AppId { name: "sketch", env_prefix: "SKETCH" };

let stop = shutdown_flag();                    // SIGTERM ends the loop cleanly
let (display, mut fb) = Display::open(APP)?;   // windowed OR takeover, decided at launch

// all input, both modes: direct Wacom pen (grabbed in takeover), raw touch
// + five-finger quit in takeover, qtfb events windowed, palm guard applied
let mut hub = InputHub::open(APP, &display);

// stamp pixels immediately, flush the panel on a clock — one batched
// update per slot, not one per pen frame (those queue up and lag)
let mut flush = InkFlush::new(Duration::from_millis(8));

while !stop.load(Ordering::Relaxed) {
    let mut fds = hub.pollfds(&display);       // append your own fds here
    libc::poll(fds.as_mut_ptr(), fds.len() as _, flush.poll_timeout_ms());

    hub.drain(&display, |ev| match ev {
        InputEvent::Pen { phase, x, y, .. } => // stamp; flush.mark(the touched rect)
        InputEvent::Touch { phase, x, y }   => // chrome taps (already palm-filtered)
        InputEvent::Quit                    => // finish the loop
        _ => {}
    });

    if let Some(r) = flush.take_due() {
        display.update(r.x0, r.y0, r.w(), r.h(), Wave::Ink);
    }
}
```

Underneath the hub: the pen is read directly from `/dev/input` at hardware
rate (AppLoad's forwarded events arrive in ~50 ms bursts and serve only as
the no-digitizer fallback), it is drained FIRST so the palm guard arms
before finger contact is judged, and the five-finger quit arrives as
`InputEvent::Quit`. `hub.pollfds()` hands you the poll entries rather than
owning your loop, so an app can wait on its own extra fds — an agent's
stdout, an IPC socket — in the same `poll()`.

Three rules of thumb baked into that shape:

- **Stamp pixels immediately, flush updates on a clock.** Drawing into the
  shared memory is free; panel updates are not. Accumulate a dirty rect and
  send it every 8–12 ms — one update per pen frame would queue and lag.
- **Read the pen directly even in windowed mode.** AppLoad's forwarded pen
  events go through xochitl's Qt loop and arrive in bursts; the digitizer
  itself streams at hardware rate with pressure and the eraser end.
  `InputHub` does this for you; the fallback to forwarded events (for
  hosts without a digitizer, e.g. a preview harness) is automatic.
- **In takeover you are the window system.** Nobody forwards input, closes
  your window, or handles the power button. Read the touch panel yourself,
  implement an exit gesture, and consider the power button
  (`libreink_input::power`) if sessions are long.

## Input policy: only the pen inks

The convention all libreink apps follow, and the reason a resting palm
never scribbles in them:

- **The pen draws. Fingers never do.** Fingers scroll, tap chrome, and
  gesture. This single policy eliminates the palm-rejection problem for
  ink; no heuristic can fully solve it, because a hand that lands before
  the pen is in range is indistinguishable from an intentional touch.
- **Gate finger taps with `PalmGuard`** (`libreink_input::palm`): arm it on
  any pen sign of life — the Wacom sees the pen from ~1 cm above the
  glass, so it usually announces itself before the hand lands — and ignore
  finger contact `within` a window. ~1500 ms near ink surfaces, a few
  hundred ms for chrome.
- **Five fingers on the glass at once = quit.** In takeover there is no
  window to close and nothing above you; this is the escape hatch, and
  `TouchDevice::drain` detects it for you (`(events, quit)`). It is a
  libreink convention (inherited from the first takeover app), not a
  platform gesture — but following it means users already know the move.

## The takeover launch chain

Takeover is a *packaging* pattern, not an API. The chain that gets you
there safely (shipped with the example, adapt the names):

```
AppLoad icon tap
  └─ appload-launch.sh        runs INSIDE xochitl's world, which is about to die —
       └─ systemd-run          so it detaches the real launch as a transient
            └─ takeover.sh     PID-1-owned unit, then exits immediately
                 ├─ systemctl stop xochitl
                 ├─ rm2fb_server &          host the vendor e-ink engine standalone
                 ├─ wait for /var/run/rm2fb.sock
                 ├─ ./your-app              Display::open() now picks the Rm2fb backend
                 └─ trap: ALWAYS systemctl start xochitl on exit
```

Two safety rules are non-negotiable:

- **Always restore xochitl** — the `trap restore EXIT INT TERM` in
  takeover.sh is what turns "my app crashed" into a shrug instead of a
  seemingly-bricked tablet. Keep an escape hatch in mind:
  `ssh root@<tablet> 'systemctl start xochitl'`.
- **Never grab input devices in windowed mode** — xochitl still owns them;
  grab the pen only when it is stopped.

The rm2fb server is [timower's rM2-stuff](https://github.com/timower/rM2-stuff)
build that dlopens the vendor `libqsgepaper.so` (reMarkable OS 3.20+) and
drives the panel standalone. Ship it next to your app or reuse one another
libreink app installed.

## Waveforms, in one paragraph

`Wave` is the vocabulary your app speaks; the display crate translates per
backend (this cheat sheet also lives in `libreink-display`'s crate docs).
`Ink` — near-binary DU with the priority flag, lowest latency, for live
strokes and chrome. `Text` — flash-free 16-level GL16, for antialiased
text on an already-white area. `Page` — partial GC16 pinned to a
room-temperature LUT (the fix for washed-out grays), the stock-quality
notebook page turn: clears old content completely without flashing.
`Print` — full-frame GL16 for PDF pages, where a partial pass would
speckle the antialiased print. Ghosting accumulates over partial updates;
clear it occasionally with `full_refresh()` (the classic e-reader blink).

## Deploying

The example's `Makefile` is the pattern: build a **static ARMv7 binary**
(musl + rust-lld, no device-side libraries), stream files over plain ssh
(the stock sshd has no SFTP), and lay them out in an AppLoad directory:

```
/home/root/xovi/exthome/appload/<your-app>/
  your-app                    the static binary
  appload-launch.sh           what the manifest points at (takeover)
  takeover.sh
  external.manifest.json      name, icon, launch target, qtfb: true/false
  icon.png
```

Manifest notes: `"qtfb": true` + `"application": <binary>` gives windowed
mode; `"qtfb": false` + `"application": <launch script>` gives takeover.
AppLoad caches manifests — after changing one, reload it (the example's
`make restart-ui`). The device has `pgrep` but no `pkill`, and busybox
coreutils: keep deploy scripts POSIX-plain.

Requirements on the tablet: a reMarkable 2 on OS 3.20+ with the
[Xovi](https://github.com/asivery/rM-xovi-extensions) +
[AppLoad](https://github.com/asivery/rm-appload) stack and ssh access.
