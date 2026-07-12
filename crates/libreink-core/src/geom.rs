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
