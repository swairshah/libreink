//! An edge toolbar in the stock-reMarkable style: a small circled button
//! pinned near a screen edge; tapping it morphs its glyph (dot → x) and
//! unfolds a clean vertical strip of tool icons beneath it. Tapping again
//! folds it away.
//!
//! Reusable across apps: the app owns the item list and what each id
//! means; the toolbar owns geometry, drawing and hit-testing. Everything
//! is drawn with the shared draw primitives — no fonts, no assets, just
//! stroke geometry, so it renders crisply at any e-ink waveform.
//!
//! ```ignore
//! let mut tb = EdgeToolbar::new(FB_W - 46, 90);
//! tb.items = vec![
//!     Item { id: 1, icon: Icon::Spark,   active: false },
//!     Item { id: 2, icon: Icon::Eye,     active: true  },
//!     Item { id: 3, icon: Icon::Refresh, active: false },
//! ];
//! tb.draw(&mut fb);                       // after any full repaint
//! match tb.hit(x, y) { ... }             // on a pen/finger press
//! ```

use crate::draw::{BLACK, WHITE};
use crate::fb::Framebuffer;
use crate::geom::Rect;

/// Strip width (also the width of the folded button's repaint box).
pub const STRIP_W: i32 = 96;
/// The toggle button's radius.
pub const BTN_R: i32 = 26;
/// One item cell's height in the unfolded strip (icon + label).
pub const CELL_H: i32 = 104;
/// Gap between the toggle button and the first item cell.
const GAP: i32 = 14;


#[derive(Clone, Copy, PartialEq)]
pub enum Icon {
    /// A four-point spark/asterisk — "generate", "do the magic".
    Spark,
    /// An eye — watching/auto; drawn lidded (a slash) when `active` is false.
    Eye,
    /// A circular refresh arrow.
    Refresh,
    /// A flat eraser block with a swipe line.
    Eraser,
    /// An undo arrow (left-curling).
    Undo,
    /// A redo arrow (right-curling — Undo mirrored).
    Redo,
    /// The pixel-grid "Pi" from the pi app icon.
    Pi,
    /// A hand-drawn squiggle — "render/generate".
    Squiggle,
    /// A power symbol — "restart/reset".
    Restart,
    /// A pen nib.
    Pen,
    /// A dashed lasso loop — "select".
    Lasso,
    /// A pixel eraser: the eraser block over a dotted trail.
    EraserPixel,
    /// A region eraser: a dashed box being struck out.
    EraserRegion,
}

pub struct Item {
    pub id: u32,
    pub icon: Icon,
    /// A tiny caption under the icon (<= 7 chars fits the strip). Icons
    /// on a 1-bit panel are ambiguous; a word is not.
    pub label: &'static str,
    /// Meaning is the app's: drawn inverted (filled cell) when true.
    pub active: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Hit {
    Toggle,
    Item(u32),
}

pub struct EdgeToolbar {
    /// Toggle button center, in page coordinates.
    pub cx: i32,
    pub cy: i32,
    pub open: bool,
    pub items: Vec<Item>,
}

impl EdgeToolbar {
    pub fn new(cx: i32, cy: i32) -> EdgeToolbar {
        EdgeToolbar { cx, cy, open: false, items: Vec::new() }
    }

    /// The full area the toolbar may have painted (button + strip when
    /// open) — repaint this from the page model to make it vanish.
    pub fn rect(&self) -> Rect {
        let x0 = self.cx - STRIP_W / 2;
        let y0 = self.cy - BTN_R - 6;
        let y1 = if self.open {
            self.cy + BTN_R + GAP + self.items.len() as i32 * CELL_H + 8
        } else {
            self.cy + BTN_R + 6
        };
        Rect { x0, y0, x1: x0 + STRIP_W - 1, y1 }.clamp_screen()
    }

    /// Where does a press land? None = not ours.
    pub fn hit(&self, x: i32, y: i32) -> Option<Hit> {
        let (dx, dy) = (x - self.cx, y - self.cy);
        if dx * dx + dy * dy <= (BTN_R + 14) * (BTN_R + 14) {
            return Some(Hit::Toggle);
        }
        if self.open {
            let x0 = self.cx - STRIP_W / 2;
            let top = self.cy + BTN_R + GAP;
            if x >= x0 && x < x0 + STRIP_W && y >= top {
                let i = (y - top) / CELL_H;
                if (i as usize) < self.items.len() {
                    return Some(Hit::Item(self.items[i as usize].id));
                }
            }
        }
        None
    }

    /// Paint the toolbar over whatever is on the framebuffer.
    pub fn draw(&self, fb: &mut Framebuffer) {
        self.draw_button(fb);
        if self.open {
            self.draw_strip(fb);
        }
    }

    fn draw_button(&self, fb: &mut Framebuffer) {
        let (cx, cy) = (self.cx, self.cy);
        /* white plate so the glyph stays readable over ink */
        fb.disc(cx, cy, BTN_R, WHITE);
        ring(fb, cx, cy, BTN_R, 2, BLACK);
        if self.open {
            /* x inside: "close" */
            let k = 9;
            fb.stroke_segment(cx - k, cy - k, cx + k, cy + k, 1, BLACK);
            fb.stroke_segment(cx - k, cy + k, cx + k, cy - k, 1, BLACK);
        } else {
            /* the stock look: a small dot, slightly off-center */
            fb.disc(cx + 3, cy - 3, 4, BLACK);
        }
    }

    fn draw_strip(&self, fb: &mut Framebuffer) {
        let x0 = self.cx - STRIP_W / 2;
        let top = self.cy + BTN_R + GAP;
        let h = self.items.len() as i32 * CELL_H;
        /* a clean white strip — borderless: it reads as part of the margin */
        fb.fill_rect(x0, top, STRIP_W, h, WHITE);
        for (i, item) in self.items.iter().enumerate() {
            let cell = top + i as i32 * CELL_H;
            let cx = x0 + STRIP_W / 2;
            let icy = cell + 38; /* icon center; caption sits below */
            if item.active {
                fb.fill_rect(cx - 28, icy - 28, 56, 56, BLACK);
            }
            let ink = if item.active { WHITE } else { BLACK };
            draw_icon(fb, item.icon, cx, icy, ink);
            if !item.label.is_empty() {
                let w = crate::draw::text_width(item.label, 2);
                fb.text(cx - w / 2, cell + 74, item.label, 2, BLACK);
            }
        }
    }
}

/* ---- glyphs ---------------------------------------------------------------- */

fn ring(fb: &mut Framebuffer, cx: i32, cy: i32, r: i32, t: i32, c: u16) {
    let steps = (r * 8).max(48);
    let mut last: Option<(i32, i32)> = None;
    for i in 0..=steps {
        let a = i as f32 / steps as f32 * std::f32::consts::TAU;
        let (x, y) = (cx + (r as f32 * a.cos()) as i32, cy + (r as f32 * a.sin()) as i32);
        if let Some((lx, ly)) = last {
            fb.stroke_segment(lx, ly, x, y, t - 1, c);
        }
        last = Some((x, y));
    }
}

fn arc(fb: &mut Framebuffer, cx: i32, cy: i32, r: i32, a0: f32, a1: f32, t: i32, c: u16) {
    let steps = 24;
    let mut last: Option<(i32, i32)> = None;
    for i in 0..=steps {
        let a = a0 + (a1 - a0) * i as f32 / steps as f32;
        let (x, y) = (cx + (r as f32 * a.cos()) as i32, cy + (r as f32 * a.sin()) as i32);
        if let Some((lx, ly)) = last {
            fb.stroke_segment(lx, ly, x, y, t, c);
        }
        last = Some((x, y));
    }
}

/// A tilted eraser block (the classic pink-eraser silhouette): an
/// outlined parallelogram at 45° with a band across its nose.
fn eraser_block(fb: &mut Framebuffer, cx: i32, cy: i32, c: u16) {
    /* corners of a 24x13 rect rotated 45° about (cx, cy) */
    let p = [
        (cx + 13, cy - 4),
        (cx + 4, cy - 13),
        (cx - 13, cy + 4),
        (cx - 4, cy + 13),
    ];
    for i in 0..4 {
        let (x0, y0) = p[i];
        let (x1, y1) = p[(i + 1) % 4];
        fb.stroke_segment(x0, y0, x1, y1, 1, c);
    }
    /* the band: separates the "grip" from the rubbing nose */
    fb.stroke_segment(cx + 4, cy + 4, cx + 8, cy - 8, 1, c);
}

fn dashed_box(fb: &mut Framebuffer, cx: i32, cy: i32, hw: i32, hh: i32, c: u16) {
    for (a0, a1) in [(-hw, -hw / 3), (hw / 3, hw)] {
        fb.stroke_segment(cx + a0, cy - hh, cx + a1, cy - hh, 1, c);
        fb.stroke_segment(cx + a0, cy + hh, cx + a1, cy + hh, 1, c);
    }
    for (a0, a1) in [(-hh, -hh / 3), (hh / 3, hh)] {
        fb.stroke_segment(cx - hw, cy + a0, cx - hw, cy + a1, 1, c);
        fb.stroke_segment(cx + hw, cy + a0, cx + hw, cy + a1, 1, c);
    }
}

fn draw_icon(fb: &mut Framebuffer, icon: Icon, cx: i32, cy: i32, c: u16) {
    match icon {
        Icon::Spark => {
            let (l, s) = (16, 11);
            fb.stroke_segment(cx, cy - l, cx, cy + l, 1, c);
            fb.stroke_segment(cx - l, cy, cx + l, cy, 1, c);
            fb.stroke_segment(cx - s, cy - s, cx + s, cy + s, 1, c);
            fb.stroke_segment(cx - s, cy + s, cx + s, cy - s, 1, c);
        }
        Icon::Eye => {
            /* almond: two arcs meeting at the corners; ringed iris */
            arc(fb, cx, cy + 11, 24, -2.2, -0.94, 1, c);
            arc(fb, cx, cy - 11, 24, 0.94, 2.2, 1, c);
            ring(fb, cx, cy, 7, 1, c);
            fb.disc(cx, cy, 3, c);
        }
        Icon::Refresh => {
            arc(fb, cx, cy, 13, -0.35, 4.4, 1, c);
            /* solid arrowhead at the arc's end (pointing along the arc) */
            let (ex, ey) = (
                cx + (13.0 * (-0.35f32).cos()) as i32,
                cy + (13.0 * (-0.35f32).sin()) as i32,
            );
            for t in 0..5 {
                fb.stroke_segment(ex - 7 + t, ey - 8 + t, ex - 7 + t, ey + 2 - t, 1, c);
            }
        }
        Icon::Eraser => {
            eraser_block(fb, cx, cy - 2, c);
            fb.stroke_segment(cx - 15, cy + 15, cx + 7, cy + 15, 1, c);
        }
        Icon::EraserPixel => {
            eraser_block(fb, cx + 3, cy - 5, c);
            /* a dotted trail it leaves behind */
            for i in 0..3 {
                fb.disc(cx - 13 + i * 9, cy + 13, 2, c);
            }
        }
        Icon::EraserRegion => {
            dashed_box(fb, cx, cy, 16, 14, c);
            eraser_block(fb, cx, cy, c);
        }
        Icon::Undo => {
            arc(fb, cx + 2, cy + 2, 13, std::f32::consts::PI, std::f32::consts::TAU - 0.9, 1, c);
            let (ex, ey) = (cx + 2 - 13, cy + 2);
            fb.stroke_segment(ex, ey, ex - 6, ey - 7, 1, c);
            fb.stroke_segment(ex, ey, ex + 8, ey - 6, 1, c);
        }
        Icon::Redo => {
            arc(fb, cx - 2, cy + 2, 13, std::f32::consts::PI + 0.9, std::f32::consts::TAU, 1, c);
            let (ex, ey) = (cx - 2 + 13, cy + 2);
            fb.stroke_segment(ex, ey, ex + 6, ey - 7, 1, c);
            fb.stroke_segment(ex, ey, ex - 8, ey - 6, 1, c);
        }
        Icon::Pi => {
            /* the pi app's pixel glyph: a blocky P with an i tucked in */
            const ROWS: [[u8; 4]; 5] = [
                [1, 1, 1, 0],
                [1, 0, 1, 0],
                [1, 1, 0, 1],
                [1, 0, 0, 1],
                [1, 0, 0, 1],
            ];
            let cell = 7;
            let (x0, y0) = (cx - 2 * cell, cy - 5 * cell / 2);
            for (r, row) in ROWS.iter().enumerate() {
                for (col, &v) in row.iter().enumerate() {
                    if v == 1 {
                        fb.fill_rect(x0 + col as i32 * cell, y0 + r as i32 * cell, cell, cell, c);
                    }
                }
            }
        }
        Icon::Restart => {
            /* power glyph: broken ring + a stem through the gap */
            arc(
                fb,
                cx,
                cy + 2,
                13,
                -std::f32::consts::FRAC_PI_2 + 0.6,
                std::f32::consts::PI * 1.5 - 0.6,
                1,
                c,
            );
            fb.stroke_segment(cx, cy - 14, cx, cy - 1, 2, c);
        }
        Icon::Squiggle => {
            /* a hand squiggle: one and a half sine waves, drawn thick */
            let mut last: Option<(i32, i32)> = None;
            for i in 0..=20 {
                let t = i as f32 / 20.0;
                let x = cx - 16 + (32.0 * t) as i32;
                let y = cy + (8.0 * (t * std::f32::consts::TAU * 1.25).sin()) as i32;
                if let Some((lx, ly)) = last {
                    fb.stroke_segment(lx, ly, x, y, 1, c);
                }
                last = Some((x, y));
            }
        }
        Icon::Pen => {
            fb.stroke_segment(cx - 12, cy + 12, cx + 8, cy - 8, 2, c);
            fb.stroke_segment(cx + 8, cy - 8, cx + 13, cy - 13, 1, c);
            fb.disc(cx - 14, cy + 14, 2, c);
        }
        Icon::Lasso => {
            /* marching-ants selection box with a corner handle */
            dashed_box(fb, cx, cy, 15, 12, c);
            fb.disc(cx + 15, cy + 12, 4, c);
        }
    }
}
