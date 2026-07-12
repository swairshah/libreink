//! Minimal libreink sketchpad for reMarkable 2.
//!
//! Four crates: `libreink-core` (framebuffer drawing, the flush clock, the
//! shutdown flag), `libreink-display` (both display backends + waveforms),
//! and `libreink-app` (the input hub) — plus libc for one `poll()` call.
//!
//! Two modes, decided by the launcher, not this code: WINDOWED (AppLoad
//! sets QTFB_KEY — used by preview harnesses) and TAKEOVER (xochitl
//! stopped, scripts/takeover.sh hosts the rm2fb server) — the low-latency
//! mode the real apps run in: updates go straight to the e-ink engine as
//! per-update DU waveforms, no compositor in the path. Exit takeover with
//! FIVE fingers on the glass at once.
//!
//! Input policy (encoded in InputHub, shared by all libreink apps): ONLY
//! THE PEN INKS — read directly from the Wacom digitizer at hardware rate
//! (~1 ms; AppLoad's forwarded events arrive in ~50 ms bursts and serve
//! only as the no-digitizer fallback). Fingers tap chrome and quit; a
//! resting palm can't scribble, and the hub's palm guard keeps it off the
//! CLEAR button too.

use libreink_app::{InputEvent, InputHub};
use libreink_core::app::{shutdown_flag, AppId};
use libreink_core::draw::{text_width, BLACK, GRAY, WHITE};
use libreink_core::event::Phase;
use libreink_core::fb::{Framebuffer, SCREEN_H, SCREEN_W};
use libreink_core::flush::InkFlush;
use libreink_display::display::{Display, Wave};
use std::sync::atomic::Ordering;
use std::time::Duration;

const APP: AppId = AppId {
    name: "libreink-sketch",
    env_prefix: "LIBREINK_SKETCH",
};

const HEADER_H: i32 = 132;
const BUTTON_X: i32 = SCREEN_W - 300;
const BUTTON_Y: i32 = 24;
const BUTTON_W: i32 = 260;
const BUTTON_H: i32 = 82;
const BRUSH_RADIUS: i32 = 5;

/// Paint the whole UI — header, CLEAR button, canvas divider — then push
/// it with `full_refresh()`: the flashing deghost pass, right at startup
/// because whatever was on the panel before us must be cleared completely.
fn draw_screen(fb: &mut Framebuffer, display: &Display) {
    fb.fill_rect(0, 0, SCREEN_W, SCREEN_H, WHITE);
    fb.text(36, 40, "LIBREINK SKETCH", 6, BLACK);
    fb.text(38, 92, "DRAW WITH THE MARKER", 3, GRAY);

    fb.rect_outline(BUTTON_X, BUTTON_Y, BUTTON_W, BUTTON_H, 4, BLACK);
    let label = "CLEAR";
    fb.text(
        BUTTON_X + (BUTTON_W - text_width(label, 4)) / 2,
        BUTTON_Y + 26,
        label,
        4,
        BLACK,
    );
    fb.fill_rect(0, HEADER_H, SCREEN_W, 3, BLACK);
    display.full_refresh();
}

/// Wipe the canvas only (the header stays), pushed as `Wave::Text`: the
/// flash-free 16-level pass. A `full_refresh()` would also work but blinks
/// the whole panel; erasing to plain white doesn't need the deghost.
fn clear_canvas(fb: &mut Framebuffer, display: &Display) {
    fb.fill_rect(0, HEADER_H + 3, SCREEN_W, SCREEN_H - HEADER_H - 3, WHITE);
    display.update(0, HEADER_H, SCREEN_W, SCREEN_H - HEADER_H, Wave::Text);
}

/// Hit-test for the CLEAR button (pen and finger taps alike).
fn inside_clear(x: i32, y: i32) -> bool {
    (BUTTON_X..BUTTON_X + BUTTON_W).contains(&x) && (BUTTON_Y..BUTTON_Y + BUTTON_H).contains(&y)
}

/// One pen frame of ink. `stroke_segment` stamps interpolated discs from
/// the previous sample (fast strokes move many pixels between samples —
/// without interpolation ink comes out dotted) and returns the touched
/// rectangle, which feeds the flush clock. Pixels land in the framebuffer
/// NOW; the panel sees them at the next flush slot.
fn draw_pen(
    phase: Phase,
    x: i32,
    y: i32,
    last: &mut Option<(i32, i32)>,
    fb: &mut Framebuffer,
    flush: &mut InkFlush,
) {
    match phase {
        Phase::Release => *last = None, /* no line may connect across a lift */
        Phase::Press | Phase::Move => {
            if y <= HEADER_H {
                *last = None; /* strokes don't start on the chrome */
                return;
            }
            let (x0, y0) = if phase == Phase::Press { (x, y) } else { last.unwrap_or((x, y)) };
            flush.mark(fb.stroke_segment(x0, y0, x, y, BRUSH_RADIUS, BLACK));
            *last = Some((x, y));
        }
    }
}

fn main() -> std::process::ExitCode {
    /* SIGINT/SIGTERM flip this flag so the loop exits cleanly — in
     * takeover, a clean exit is what lets takeover.sh restore xochitl. */
    let stop = shutdown_flag();

    let (display, mut fb) = match Display::open(APP) {
        Ok(opened) => opened,
        Err(error) => {
            eprintln!("{}: could not open display: {error}", APP.name);
            return std::process::ExitCode::FAILURE;
        }
    };

    /* All input, both modes: direct Wacom pen (grabbed in takeover), raw
     * touch + five-finger quit in takeover, qtfb events windowed, palm
     * guard applied — the hub does the whole dance. */
    let mut hub = InputHub::open(APP, &display);

    /* Stamp pixels immediately, flush the panel on a clock: one batched
     * update per slot, not one per pen frame (those queue up and lag). */
    let mut flush = InkFlush::new(if display.is_takeover() {
        Duration::from_millis(8)
    } else {
        Duration::from_millis(12) /* windowed updates pace the compositor */
    });

    draw_screen(&mut fb, &display);
    /* keep every disc off the header, even mid-segment */
    fb.set_clip(HEADER_H + 3, SCREEN_H);

    let mut last: Option<(i32, i32)> = None;
    let mut quit = false;

    while !quit && !stop.load(Ordering::Relaxed) {
        let mut fds = hub.pollfds(&display);
        if unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as _, flush.poll_timeout_ms()) } < 0 {
            continue; /* EINTR: a signal landed; the loop condition decides */
        }

        hub.drain(&display, |ev| match ev {
            InputEvent::Pen { phase: Phase::Press, x, y, .. }
            | InputEvent::Touch { phase: Phase::Press, x, y }
                if inside_clear(x, y) =>
            {
                last = None;
                flush.clear(); /* the wipe repaints everything pending */
                clear_canvas(&mut fb, &display);
            }
            InputEvent::Pen { phase, x, y, .. } => {
                draw_pen(phase, x, y, &mut last, &mut fb, &mut flush)
            }
            InputEvent::Quit => quit = true,
            _ => {} /* other fingers, keys: this app has no use for them */
        });

        if let Some(r) = flush.take_due() {
            display.update(r.x0, r.y0, r.w(), r.h(), Wave::Ink);
        }
    }

    /* whatever was stamped since the last flush still reaches the panel */
    if let Some(r) = flush.take() {
        display.update(r.x0, r.y0, r.w(), r.h(), Wave::Ink);
    }
    std::process::ExitCode::SUCCESS
}
