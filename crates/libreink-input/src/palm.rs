//! Palm rejection: the timing heuristic every libreink app shares.
//!
//! The Wacom digitizer sees the pen from ~1 cm above the glass, so the pen
//! almost always announces itself before the hand carrying it lands. Arm
//! the guard on ANY pen sign of life (hover included — feed it `Pen::drain`'s
//! return value, or the AppLoad pen events in windowed mode), then ask
//! `within(window)` before acting on finger contact.
//!
//! Window sizes in practice: ~1500 ms for ink surfaces (a writing hand
//! rests between strokes), a few hundred ms for chrome like buttons and
//! scroll (where a stale guard is more annoying than a stray tap).
//!
//! Known blind spot, by design: a hand that lands BEFORE the pen enters
//! hover range is indistinguishable from an intentional touch. The apps
//! blunt this by never letting fingers ink at all — fingers scroll and tap
//! chrome, only the pen draws. Do the same.

use std::time::{Duration, Instant};

/// The conventional guard window for ink surfaces.
pub const PEN_TIMEOUT: Duration = Duration::from_millis(1500);

#[derive(Default)]
pub struct PalmGuard {
    last_pen: Option<Instant>,
}

impl PalmGuard {
    /// The pen showed a sign of life (touch, move, or hover).
    pub fn arm(&mut self) {
        self.last_pen = Some(Instant::now());
    }

    /// Was the pen seen within `window`? Gate finger contact on this.
    pub fn within(&self, window: Duration) -> bool {
        self.last_pen.is_some_and(|t| t.elapsed() < window)
    }
}
