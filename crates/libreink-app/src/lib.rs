//! libreink-app: the session layer — input, unified.
//!
//! Every libreink app repeats the same input dance: open the pen, grab it
//! only in takeover, open the touch panel only in takeover, drain the pen
//! FIRST so the palm guard arms before fingers are judged, translate the
//! five-finger quit, and keep the windowed (qtfb) events as a fallback
//! without ever double-reporting the pen. `InputHub` is that dance, done
//! once, emitting plain [`InputEvent`]s.
//!
//! It deliberately does NOT own your main loop: `pollfds()` hands you the
//! poll entries so real apps can wait on their own extra fds (an agent's
//! stdout, an IPC socket, a keyboard) in the same `poll()` call.
//!
//! The input policy encoded here is the one all libreink apps follow:
//! only the pen inks; fingers are chrome and gestures, and finger contact
//! is suppressed while the pen is (or was just) near the glass. See
//! GUIDE.md in the repository root.

use libreink_core::app::AppId;
use libreink_core::event::Phase;
use libreink_display::display::Display;
use libreink_display::qtfb::Event;
use libreink_input::palm::{PalmGuard, PEN_TIMEOUT};
use libreink_input::pen::{Pen, PenPhase};
use libreink_input::touch::TouchDevice;
use std::time::Duration;

/// One input, whatever the runtime mode.
pub enum InputEvent {
    /// The pen. In takeover (direct Wacom) `pressure` is the real 0..4095
    /// reading and `eraser` reports the Marker's tail end; windowed
    /// AppLoad events carry neither (0 / false).
    Pen { phase: Phase, x: i32, y: i32, pressure: i32, eraser: bool },
    /// A finger that survived the palm guard. Chrome and gestures only —
    /// libreink apps do not ink with fingers.
    Touch { phase: Phase, x: i32, y: i32 },
    /// AppLoad's on-screen keyboard (windowed mode only).
    Key { code: i32, pressed: bool },
    /// Five fingers on the glass (takeover) or the window was closed
    /// (windowed). Finish the loop and exit cleanly.
    Quit,
}

pub struct InputHub {
    pen: Option<Pen>,
    touch: Option<TouchDevice>,
    palm: PalmGuard,
    touch_guard: Duration,
}

impl InputHub {
    /// Open whatever the current mode needs: the Wacom digitizer whenever
    /// one exists (grabbed in takeover, listen-only windowed), the raw
    /// touch panel only in takeover (windowed finger events arrive on the
    /// qtfb socket instead).
    pub fn open(app: AppId, display: &Display) -> InputHub {
        let pen = Pen::open(app);
        let touch = if display.is_takeover() {
            if let Some(p) = pen.as_ref() {
                p.grab();
            }
            TouchDevice::open(app).ok()
        } else {
            None
        };
        InputHub { pen, touch, palm: PalmGuard::default(), touch_guard: PEN_TIMEOUT }
    }

    /// Shrink the palm window for finger events (default: the ~1500 ms
    /// ink-surface convention). Apps with pure-chrome surfaces may prefer
    /// a few hundred ms.
    pub fn touch_guard(mut self, window: Duration) -> InputHub {
        self.touch_guard = window;
        self
    }

    /// The guard itself, for apps that gate different surfaces with
    /// different windows.
    pub fn palm(&self) -> &PalmGuard {
        &self.palm
    }

    /// Poll entries for the hub's devices plus the display socket — pass
    /// to `libc::poll`, appending your own fds as needed. Absent devices
    /// become fd -1, which poll ignores.
    pub fn pollfds(&self, display: &Display) -> [libc::pollfd; 3] {
        let entry = |fd| libc::pollfd { fd, events: libc::POLLIN, revents: 0 };
        [
            entry(display.raw_fd()),
            entry(self.pen.as_ref().map_or(-1, |p| p.raw_fd())),
            entry(self.touch.as_ref().map_or(-1, |t| t.raw_fd())),
        ]
    }

    /// Drain everything queued, in guard-safe order, calling `on` for each
    /// event. Call once per main-loop wakeup.
    pub fn drain(&mut self, display: &Display, mut on: impl FnMut(InputEvent)) {
        /* the pen first: it arms the palm guard (hover included) before
         * any finger contact from this wakeup is judged */
        let direct_pen = self.pen.is_some();
        if let Some(p) = self.pen.as_mut() {
            let palm = &mut self.palm;
            let seen = p.drain(|p, ph| {
                on(InputEvent::Pen {
                    phase: match ph {
                        PenPhase::Press => Phase::Press,
                        PenPhase::Move => Phase::Move,
                        PenPhase::Release => Phase::Release,
                    },
                    x: p.sx,
                    y: p.sy,
                    pressure: p.pressure,
                    eraser: p.rubber,
                });
            });
            if seen {
                palm.arm();
            }
        }

        /* takeover fingers: raw panel events, palm-filtered, quit gesture */
        if let Some(t) = self.touch.as_mut() {
            let (events, quit) = t.drain();
            if quit {
                on(InputEvent::Quit);
            }
            for e in events {
                if !self.palm.within(self.touch_guard) {
                    on(InputEvent::Touch { phase: e.phase, x: e.x, y: e.y });
                }
            }
        }

        /* windowed events from the qtfb socket. With a real digitizer the
         * pen frames already arrived above, milliseconds ago — drop the
         * forwarded copies instead of double-drawing. */
        while let Some(ev) = display.try_next_event() {
            match ev {
                Event::Touch { phase, x, y, .. } => {
                    if !self.palm.within(self.touch_guard) {
                        on(InputEvent::Touch { phase, x, y });
                    }
                }
                Event::Pen { phase, x, y, .. } => {
                    self.palm.arm();
                    if !direct_pen {
                        on(InputEvent::Pen { phase, x, y, pressure: 0, eraser: false });
                    }
                }
                Event::Key { code, pressed } => on(InputEvent::Key { code, pressed }),
                Event::Closed => on(InputEvent::Quit),
                Event::Interrupted => break,
                Event::Other => {}
            }
        }
    }
}
