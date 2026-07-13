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
/// One item cell's height in the unfolded strip.
pub const CELL_H: i32 = 92;
/// Gap between the toggle button and the first item cell.
const GAP: i32 = 14;

const GRAY: u16 = 0x8410; /* mid gray, RGB565 */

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
        fb.fill_rect(x0, top, STRIP_W, h, WHITE);
        /* a hairline on the inner (page-facing) edge only — clean, like
         * the stock strip which reads as part of the margin */
        fb.fill_rect(x0, top, 1, h, GRAY);
        fb.fill_rect(x0 + STRIP_W - 1, top, 1, h, GRAY);
        for (i, item) in self.items.iter().enumerate() {
            let cy = top + i as i32 * CELL_H + CELL_H / 2;
            let cx = x0 + STRIP_W / 2;
            if item.active {
                fb.fill_rect(cx - 30, cy - 30, 60, 60, BLACK);
            }
            let ink = if item.active { WHITE } else { BLACK };
            draw_icon(fb, item.icon, cx, cy, ink);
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
            /* almond: two arcs meeting at the corners */
            arc(fb, cx, cy + 10, 22, -2.25, -0.9, 1, c);
            arc(fb, cx, cy - 10, 22, 0.9, 2.25, 1, c);
            fb.disc(cx, cy, 5, c);
        }
        Icon::Refresh => {
            arc(fb, cx, cy, 14, -0.5, 4.2, 1, c);
            /* arrowhead at the arc's end */
            let (ex, ey) = (cx + (14.0 * (-0.5f32).cos()) as i32, cy + (14.0 * (-0.5f32).sin()) as i32);
            fb.stroke_segment(ex, ey, ex - 8, ey - 3, 1, c);
            fb.stroke_segment(ex, ey, ex + 2, ey - 9, 1, c);
        }
        Icon::Eraser => {
            fb.rect_outline(cx - 14, cy - 10, 28, 16, 2, c);
            fb.stroke_segment(cx - 18, cy + 14, cx + 18, cy + 14, 1, c);
        }
        Icon::Undo => {
            arc(fb, cx + 2, cy + 2, 13, std::f32::consts::PI, std::f32::consts::TAU - 0.9, 1, c);
            let (ex, ey) = (cx + 2 - 13, cy + 2);
            fb.stroke_segment(ex, ey, ex - 6, ey - 7, 1, c);
            fb.stroke_segment(ex, ey, ex + 8, ey - 6, 1, c);
        }
        Icon::Pen => {
            fb.stroke_segment(cx - 12, cy + 12, cx + 8, cy - 8, 2, c);
            fb.stroke_segment(cx + 8, cy - 8, cx + 13, cy - 13, 1, c);
            fb.disc(cx - 14, cy + 14, 2, c);
        }
        Icon::Lasso => {
            /* a dashed loop with a little tail */
            let n = 8;
            for i in 0..n {
                let a0 = i as f32 / n as f32 * std::f32::consts::TAU;
                let a1 = a0 + 0.55;
                arc(fb, cx, cy - 2, 13, a0, a1, 1, c);
            }
            fb.stroke_segment(cx + 9, cy + 8, cx + 15, cy + 15, 1, c);
        }
        Icon::EraserPixel => {
            fb.rect_outline(cx - 6, cy - 14, 20, 14, 2, c);
            for i in 0..4 {
                fb.disc(cx - 14 + i * 8, cy + 10, 2, c);
            }
        }
        Icon::EraserRegion => {
            /* dashed box */
            for (x0, x1) in [(-14, -5), (2, 11)] {
                fb.stroke_segment(cx + x0, cy - 12, cx + x1, cy - 12, 1, c);
                fb.stroke_segment(cx + x0, cy + 12, cx + x1, cy + 12, 1, c);
            }
            for (y0, y1) in [(-12, -3), (4, 12)] {
                fb.stroke_segment(cx - 14, cy + y0, cx - 14, cy + y1, 1, c);
                fb.stroke_segment(cx + 14, cy + y0, cx + 14, cy + y1, 1, c);
            }
            fb.stroke_segment(cx - 8, cy - 6, cx + 8, cy + 6, 1, c);
        }
    }
}
