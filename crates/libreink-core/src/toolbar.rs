//! An edge toolbar in the stock-reMarkable style: a small circled button
//! pinned near a screen edge; tapping it morphs its glyph (dot → x) and
//! unfolds a clean vertical strip of labeled tool icons beneath it.
//! Tapping again folds it away.
//!
//! Apps configure it with a [`Feature`] list — which buttons exist and in
//! what order — and feed live [`State`] at draw time; presses come back as
//! semantic [`Action`]s. The toolbar owns geometry, glyphs, labels,
//! active/enabled derivation and hit-testing; the app owns all state and
//! what each action does. Everything is drawn with the shared draw
//! primitives — no fonts, no assets, just stroke geometry, so it renders
//! crisply at any e-ink waveform.
//!
//! ```ignore
//! let tb = EdgeToolbar::new(FB_W - 52, 96, vec![
//!     Feature::Undo, Feature::Redo, Feature::Select,
//!     Feature::Eraser, Feature::Nudge, Feature::PiMode,
//! ]);
//! tb.draw(&mut fb, &State { can_undo, pi_auto, ..Default::default() });
//! match tb.hit(x, y) {
//!     Some(Action::Toggle) => { tb.open = !tb.open; /* repaint */ }
//!     Some(Action::Nudge) => { /* offer the page to pi now */ }
//!     ...
//! }
//! ```

use crate::draw::{BLACK, LIGHT, WHITE};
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

/// What the marker's rubber end (or the eraser tool) does. Apps persist
/// the choice via [`EraserMode::key`] and cycle it with [`EraserMode::next`]
/// on an [`Action::Eraser`] press.
#[derive(Clone, Copy, PartialEq, Default)]
pub enum EraserMode {
    /// Whole strokes vanish at a touch (the quick-sheets default).
    #[default]
    Object,
    /// Only what the rubber actually covers is removed.
    Pixel,
    /// Circle a region; on lift everything inside goes.
    Region,
}

impl EraserMode {
    pub fn key(self) -> &'static str {
        match self {
            EraserMode::Object => "object",
            EraserMode::Pixel => "pixel",
            EraserMode::Region => "region",
        }
    }
    pub fn from_key(s: &str) -> EraserMode {
        match s {
            "pixel" => EraserMode::Pixel,
            "region" => EraserMode::Region,
            _ => EraserMode::Object,
        }
    }
    pub fn next(self) -> EraserMode {
        match self {
            EraserMode::Object => EraserMode::Pixel,
            EraserMode::Pixel => EraserMode::Region,
            EraserMode::Region => EraserMode::Object,
        }
    }
    fn icon(self) -> Icon {
        match self {
            EraserMode::Object => Icon::Eraser,
            EraserMode::Pixel => Icon::EraserPixel,
            EraserMode::Region => Icon::EraserRegion,
        }
    }
    fn label(self) -> &'static str {
        match self {
            EraserMode::Object => "ERASE",
            EraserMode::Pixel => "PIXEL",
            EraserMode::Region => "REGION",
        }
    }
}

/// What the pen tip does — the radio group behind [`Feature::Tool`].
/// Apps persist the choice via [`Tool::key`].
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub enum Tool {
    #[default]
    Pen,
    Eraser,
    Lasso,
    /// A chisel marker laying a light gray wash under the ink.
    Highlighter,
}

impl Tool {
    pub fn key(self) -> &'static str {
        match self {
            Tool::Pen => "pen",
            Tool::Eraser => "eraser",
            Tool::Lasso => "lasso",
            Tool::Highlighter => "highlighter",
        }
    }
    pub fn from_key(s: &str) -> Tool {
        match s {
            "eraser" => Tool::Eraser,
            "lasso" => Tool::Lasso,
            "highlighter" => Tool::Highlighter,
            _ => Tool::Pen,
        }
    }
}

/// One strip button an app opts into. The order of the app's `Vec<Feature>`
/// is the top-to-bottom order of the strip.
#[derive(Clone, Copy, PartialEq)]
pub enum Feature {
    /// Grayed until [`State::can_undo`].
    Undo,
    /// Grayed until [`State::can_redo`].
    Redo,
    /// Arm/cancel the lasso selection; inverted while [`State::selecting`].
    Select,
    /// Cycle the rubber Object → Pixel → Region ([`State::eraser`] shows
    /// the current mode; inverted when it isn't Object).
    Eraser,
    /// A pen-tip radio button; the one matching [`State::tool`] inverts.
    /// `Tool(Eraser)` renders the current [`State::eraser`] mode (icon AND
    /// caption) — the convention is: first tap selects the tool, tapping
    /// it again cycles the mode (the app implements the cycle).
    Tool(Tool),
    /// Ask the agent to act on the page right now.
    Nudge,
    /// The agent's AUTO/OFF switch; inverted (and labeled AUTO) while
    /// [`State::pi_auto`].
    PiMode,
    /// Full-panel deghost flash.
    Refresh,
    /// Retire the agent's conversation, start fresh.
    NewSession,
    /// Pick the agent's handwriting face ("Aa").
    Font,
    /// Previous page; grayed on page 1.
    PagePrev,
    /// The "cur/count" indicator; tapping asks for a go-to dialog.
    PageGoTo,
    /// Next page.
    PageNext,
    /// Insert a fresh blank page after the current page.
    PageAdd,
    Home,
    /// An app-specific button; comes back as [`Action::Custom`]`(id)`.
    Custom { id: u32, icon: Icon, label: &'static str },
}

/// Live app state the strip renders from. Passed to [`EdgeToolbar::draw`]
/// each time; the toolbar itself stores nothing but config and open/closed,
/// so the drawing can never drift from the app's truth.
#[derive(Clone, Default)]
pub struct State {
    pub can_undo: bool,
    pub can_redo: bool,
    /// A lasso selection is armed or held.
    pub selecting: bool,
    pub eraser: EraserMode,
    pub tool: Tool,
    /// The agent acts on its own (true) or only when nudged (false).
    pub pi_auto: bool,
    /// 1-based (current, count) for the page cluster.
    pub page: (usize, usize),
}

/// What a press meant. The toolbar never mutates app state — even
/// `Toggle` leaves flipping [`EdgeToolbar::open`] (and restoring the page
/// under the strip) to the app, which knows how to repaint.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Action {
    Toggle,
    Undo,
    Redo,
    Select,
    /// Cycle [`State::eraser`] with [`EraserMode::next`] and persist it.
    Eraser,
    Tool(Tool),
    Nudge,
    PiMode,
    Refresh,
    NewSession,
    Font,
    PagePrev,
    PageGoTo,
    PageNext,
    PageAdd,
    Home,
    Custom(u32),
}

pub struct EdgeToolbar {
    /// Toggle button center, in page coordinates.
    pub cx: i32,
    pub cy: i32,
    pub open: bool,
    pub features: Vec<Feature>,
}

impl EdgeToolbar {
    pub fn new(cx: i32, cy: i32, features: Vec<Feature>) -> EdgeToolbar {
        EdgeToolbar { cx, cy, open: false, features }
    }

    /// The full area the toolbar may have painted (button + strip when
    /// open) — repaint this from the page model to make it vanish.
    pub fn rect(&self) -> Rect {
        let x0 = self.cx - STRIP_W / 2;
        let y0 = self.cy - BTN_R - 6;
        let y1 = if self.open {
            self.cy + BTN_R + GAP + self.features.len() as i32 * CELL_H + 8
        } else {
            self.cy + BTN_R + 6
        };
        Rect { x0, y0, x1: x0 + STRIP_W - 1, y1 }.clamp_screen()
    }

    /// Where does a press land? None = not ours. Disabled (grayed) buttons
    /// still answer — their actions no-op harmlessly in the app.
    pub fn hit(&self, x: i32, y: i32) -> Option<Action> {
        let (dx, dy) = (x - self.cx, y - self.cy);
        if dx * dx + dy * dy <= (BTN_R + 14) * (BTN_R + 14) {
            return Some(Action::Toggle);
        }
        if self.open {
            let x0 = self.cx - STRIP_W / 2;
            let top = self.cy + BTN_R + GAP;
            if x >= x0 && x < x0 + STRIP_W && y >= top {
                let i = (y - top) / CELL_H;
                if let Some(f) = self.features.get(i as usize) {
                    return Some(match f {
                        Feature::Undo => Action::Undo,
                        Feature::Redo => Action::Redo,
                        Feature::Select => Action::Select,
                        Feature::Eraser => Action::Eraser,
                        Feature::Tool(t) => Action::Tool(*t),
                        Feature::Nudge => Action::Nudge,
                        Feature::PiMode => Action::PiMode,
                        Feature::Refresh => Action::Refresh,
                        Feature::NewSession => Action::NewSession,
                        Feature::Font => Action::Font,
                        Feature::PagePrev => Action::PagePrev,
                        Feature::PageGoTo => Action::PageGoTo,
                        Feature::PageNext => Action::PageNext,
                        Feature::PageAdd => Action::PageAdd,
                        Feature::Home => Action::Home,
                        Feature::Custom { id, .. } => Action::Custom(*id),
                    });
                }
            }
        }
        None
    }

    /// Paint the toolbar over whatever is on the framebuffer.
    pub fn draw(&self, fb: &mut Framebuffer, st: &State) {
        self.draw_button(fb);
        if self.open {
            self.draw_strip(fb, st);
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

    fn draw_strip(&self, fb: &mut Framebuffer, st: &State) {
        let x0 = self.cx - STRIP_W / 2;
        let top = self.cy + BTN_R + GAP;
        let h = self.features.len() as i32 * CELL_H;
        /* a clean white strip — borderless: it reads as part of the margin */
        fb.fill_rect(x0, top, STRIP_W, h, WHITE);
        for (i, f) in self.features.iter().enumerate() {
            let cell = top + i as i32 * CELL_H;
            let cx = x0 + STRIP_W / 2;
            let icy = cell + 38; /* icon center; caption sits below */
            let (glyph, label, active, enabled) = look(*f, st);
            if active {
                fb.fill_rect(cx - 28, icy - 28, 56, 56, BLACK);
            }
            let ink = match (active, enabled) {
                (true, _) => WHITE,
                (false, true) => BLACK,
                (false, false) => LIGHT,
            };
            match glyph {
                Glyph::Icon(icon) => draw_icon(fb, icon, cx, icy, ink),
                Glyph::Text(s, scale) => {
                    let w = crate::draw::text_width(&s, scale);
                    fb.text(cx - w / 2, icy - scale * 4, &s, scale, ink);
                }
            }
            if !label.is_empty() {
                let w = crate::draw::text_width(label, 2);
                fb.text(cx - w / 2, cell + 74, label, 2, if enabled { BLACK } else { LIGHT });
            }
        }
    }
}

/// What a feature's cell shows at its icon center.
enum Glyph {
    Icon(Icon),
    Text(String, i32),
}

/// Derive a feature's cell — glyph, caption, inverted?, grayed? — from
/// the app state.
fn look(f: Feature, st: &State) -> (Glyph, &'static str, bool, bool) {
    let i = Glyph::Icon; /* brevity below */
    match f {
        Feature::Undo => (i(Icon::Undo), "UNDO", false, st.can_undo),
        Feature::Redo => (i(Icon::Redo), "REDO", false, st.can_redo),
        Feature::Select => (i(Icon::Lasso), "SELECT", st.selecting, true),
        Feature::Eraser => {
            (i(st.eraser.icon()), st.eraser.label(), st.eraser != EraserMode::Object, true)
        }
        Feature::Tool(t) => {
            let (icon, label) = match t {
                Tool::Pen => (Icon::Pen, "PEN"),
                Tool::Eraser => (st.eraser.icon(), st.eraser.label()),
                Tool::Lasso => (Icon::Lasso, "SELECT"),
                Tool::Highlighter => (Icon::Highlighter, "MARKER"),
            };
            (i(icon), label, st.tool == t, true)
        }
        Feature::Nudge => (i(Icon::Squiggle), "NUDGE", false, true),
        Feature::PiMode => (i(Icon::Pi), if st.pi_auto { "AUTO" } else { "OFF" }, st.pi_auto, true),
        Feature::Refresh => (i(Icon::Refresh), "CLEAN", false, true),
        Feature::NewSession => (i(Icon::Restart), "NEW SES", false, true),
        Feature::Font => (Glyph::Text("Aa".into(), 3), "FONT", false, true),
        Feature::PagePrev => (i(Icon::Prev), "", false, st.page.0 > 1),
        Feature::PageGoTo => {
            (Glyph::Text(format!("{}/{}", st.page.0, st.page.1), 2), "PAGE", false, true)
        }
        Feature::PageNext => (i(Icon::Next), "", false, true),
        Feature::PageAdd => (i(Icon::PageAdd), "ADD PAGE", false, true),
        Feature::Home => (i(Icon::Home), "HOME", false, true),
        Feature::Custom { icon, label, .. } => (i(icon), label, false, true),
    }
}

/* ---- glyphs ---------------------------------------------------------------- */

#[derive(Clone, Copy, PartialEq)]
pub enum Icon {
    /// A four-point spark/asterisk — "generate", "do the magic".
    Spark,
    /// An eye — watching/auto; ringed iris.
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
    /// A hand-drawn squiggle — "render/generate/nudge".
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
    /// A left chevron — previous page.
    Prev,
    /// A right chevron — next page.
    Next,
    /// A page outline with a plus — insert a blank page.
    PageAdd,
    /// A house outline.
    Home,
    /// A chisel-tip marker over a wash band.
    Highlighter,
}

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
        Icon::Prev => {
            fb.stroke_segment(cx + 7, cy - 13, cx - 7, cy, 2, c);
            fb.stroke_segment(cx - 7, cy, cx + 7, cy + 13, 2, c);
        }
        Icon::Next => {
            fb.stroke_segment(cx - 7, cy - 13, cx + 7, cy, 2, c);
            fb.stroke_segment(cx + 7, cy, cx - 7, cy + 13, 2, c);
        }
        Icon::PageAdd => {
            let (x0, y0, x1, y1) = (cx - 13, cy - 17, cx + 13, cy + 17);
            fb.stroke_segment(x0, y0, x1 - 7, y0, 1, c);
            fb.stroke_segment(x1 - 7, y0, x1, y0 + 7, 1, c);
            fb.stroke_segment(x1, y0 + 7, x1, y1, 1, c);
            fb.stroke_segment(x1, y1, x0, y1, 1, c);
            fb.stroke_segment(x0, y1, x0, y0, 1, c);
            fb.stroke_segment(cx - 7, cy + 1, cx + 7, cy + 1, 1, c);
            fb.stroke_segment(cx, cy - 6, cx, cy + 8, 1, c);
        }
        Icon::Highlighter => {
            /* the wash band it lays down */
            fb.fill_rect(cx - 16, cy + 9, 32, 8, c);
            /* the barrel at 45deg, chisel tip touching the band */
            fb.stroke_segment(cx - 6, cy + 5, cx + 10, cy - 11, 4, c);
            fb.stroke_segment(cx + 10, cy - 11, cx + 15, cy - 16, 2, c);
        }
        Icon::Home => {
            /* roof */
            fb.stroke_segment(cx - 15, cy - 1, cx, cy - 14, 1, c);
            fb.stroke_segment(cx, cy - 14, cx + 15, cy - 1, 1, c);
            /* walls + floor */
            fb.stroke_segment(cx - 10, cy - 3, cx - 10, cy + 13, 1, c);
            fb.stroke_segment(cx + 10, cy - 3, cx + 10, cy + 13, 1, c);
            fb.stroke_segment(cx - 10, cy + 13, cx + 10, cy + 13, 1, c);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tb() -> EdgeToolbar {
        EdgeToolbar::new(1352, 96, vec![
            Feature::Undo,
            Feature::Redo,
            Feature::Eraser,
            Feature::PageGoTo,
            Feature::PageAdd,
            Feature::Custom { id: 42, icon: Icon::Spark, label: "MAGIC" },
        ])
    }

    /// Cell centers map to the configured features, in order.
    #[test]
    fn hit_maps_cells_to_actions() {
        let mut t = tb();
        t.open = true;
        let top = t.cy + BTN_R + GAP;
        let expect = [
            Action::Undo,
            Action::Redo,
            Action::Eraser,
            Action::PageGoTo,
            Action::PageAdd,
            Action::Custom(42),
        ];
        for (i, want) in expect.iter().enumerate() {
            let y = top + i as i32 * CELL_H + CELL_H / 2;
            assert_eq!(t.hit(t.cx, y), Some(*want), "cell {i}");
        }
        /* just past the last cell: page territory */
        assert_eq!(t.hit(t.cx, top + 6 * CELL_H + 1), None);
    }

    /// The toggle button answers whether open or closed; a closed strip
    /// doesn't eat page presses.
    #[test]
    fn toggle_and_closed_strip() {
        let mut t = tb();
        assert_eq!(t.hit(t.cx, t.cy), Some(Action::Toggle));
        let below = t.cy + BTN_R + GAP + CELL_H / 2;
        assert_eq!(t.hit(t.cx, below), None, "closed strip must not swallow");
        t.open = true;
        assert_eq!(t.hit(t.cx, t.cy), Some(Action::Toggle));
    }

    /// rect() covers the strip exactly when open and only the button when
    /// closed (so folding repaints the right region).
    #[test]
    fn rect_tracks_open_state() {
        let mut t = tb();
        let closed = t.rect();
        assert!(closed.y1 <= t.cy + BTN_R + 6);
        t.open = true;
        let open = t.rect();
        assert!(open.y1 >= t.cy + BTN_R + GAP + 6 * CELL_H);
        assert_eq!(open.x0, t.cx - STRIP_W / 2);
    }
}
