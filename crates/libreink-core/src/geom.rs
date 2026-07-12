//! The ink vocabulary: the types a page of handwriting is made of.
//!
//! These live in core (rather than the page-model crate) because they are
//! the currency between crates: the SVG renderer emits `Stroke`s and
//! `TextRun`s, page models store them, apps animate them.

pub const USER_GRAY: u8 = 0; /* user ink: black */
pub const AI_GRAY: u8 = 110; /* AI ink: mid gray, distinct on GL16 */

#[derive(Clone, Copy)]
pub struct Pt {
    pub x: f32,
    pub y: f32,
    pub r: f32, /* stamp radius, px */
}

#[derive(Clone)]
pub struct Stroke {
    /// Stable per-page id (assigned when the stroke lands in a Page;
    /// 0 = not yet adopted). Selection and undo hold (Owner, id) refs, so
    /// they survive page flips and concurrent AI patches. Apps without
    /// that machinery just leave it 0.
    pub id: u64,
    pub pts: Vec<Pt>,
    pub gray: u8,
}

/// A run of TYPESET text (as opposed to plotter-stroke Hershey text):
/// rendered with a real outline font (libreink-text) rather than as pen
/// strokes. Lives on a patch so it erases/undoes/snapshots as a unit.
#[derive(Clone)]
pub struct TextRun {
    pub x: f32, /* baseline start, page px */
    pub y: f32,
    pub size: f32,
    pub gray: u8, /* USER_GRAY on screen; AI_GRAY only tags AI snapshots */
    pub text: String,
}

use crate::fb::{SCREEN_H, SCREEN_W};

/// An inclusive pixel rectangle — the unit of dirty tracking and partial
/// e-ink updates.
#[derive(Clone, Copy, PartialEq)]
pub struct Rect {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32, /* inclusive */
    pub y1: i32,
}

impl Rect {
    pub fn union(self, o: Rect) -> Rect {
        Rect {
            x0: self.x0.min(o.x0),
            y0: self.y0.min(o.y0),
            x1: self.x1.max(o.x1),
            y1: self.y1.max(o.y1),
        }
    }
    pub fn pad(self, p: i32) -> Rect {
        Rect { x0: self.x0 - p, y0: self.y0 - p, x1: self.x1 + p, y1: self.y1 + p }
    }
    pub fn clamp_screen(self) -> Rect {
        Rect {
            x0: self.x0.clamp(0, SCREEN_W - 1),
            y0: self.y0.clamp(0, SCREEN_H - 1),
            x1: self.x1.clamp(0, SCREEN_W - 1),
            y1: self.y1.clamp(0, SCREEN_H - 1),
        }
    }
    pub fn w(&self) -> i32 {
        self.x1 - self.x0 + 1
    }
    pub fn h(&self) -> i32 {
        self.y1 - self.y0 + 1
    }
}
