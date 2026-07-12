//! The fast-ink batching pattern, as a type.
//!
//! The golden rule of live ink: stamp pixels into the framebuffer the
//! moment they arrive (that part is free), but send the PANEL update on a
//! clock — one combined region every ~10 ms — because updates queue in the
//! display engine and one-per-pen-frame lags visibly behind the pen.
//!
//! `mark()` what you touched; ask `poll_timeout_ms()` how long the main
//! loop may sleep; `take_due()` hands back the union region when a flush
//! slot arrives. (`take()` flushes unconditionally — the app-exit drain.)

use crate::geom::Rect;
use std::time::{Duration, Instant};

pub struct InkFlush {
    interval: Duration,
    dirty: Option<Rect>,
    last: Instant,
}

impl InkFlush {
    /// ~8 ms suits takeover, ~12 ms windowed (pacing the compositor).
    pub fn new(interval: Duration) -> Self {
        Self { interval, dirty: None, last: Instant::now() }
    }

    /// Grow the pending region by `r`.
    pub fn mark(&mut self, r: Rect) {
        self.dirty = Some(match self.dirty {
            None => r,
            Some(d) => d.union(r),
        });
    }

    /// Drop whatever is pending (e.g. the surface was just repainted whole).
    pub fn clear(&mut self) {
        self.dirty = None;
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty.is_some()
    }

    /// poll() timeout: sleep forever when clean (-1 — input wakes the
    /// loop), else just long enough that the next flush slot is honored
    /// even if the pen goes silent.
    pub fn poll_timeout_ms(&self) -> i32 {
        match self.dirty {
            None => -1,
            Some(_) => self
                .interval
                .saturating_sub(self.last.elapsed())
                .as_millis() as i32,
        }
    }

    /// The pending region, clamped to the screen, if a flush is due.
    pub fn take_due(&mut self) -> Option<Rect> {
        if self.last.elapsed() < self.interval {
            return None;
        }
        self.take()
    }

    /// The pending region regardless of the clock (final flush on exit).
    pub fn take(&mut self) -> Option<Rect> {
        let r = self.dirty.take()?;
        self.last = Instant::now();
        Some(r.clamp_screen())
    }
}
