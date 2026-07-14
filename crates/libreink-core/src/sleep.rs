//! A small save-under sleep badge for takeover apps.
//!
//! E-ink keeps the current image without power, so replacing the whole page
//! with a dedicated sleep screen throws away useful context. This overlay
//! leaves the current surface untouched except for a compact top-right badge;
//! `restore` puts the covered pixels back exactly on wake.

use crate::draw::{BLACK, WHITE};
use crate::fb::{Framebuffer, SCREEN_W};
use crate::geom::Rect;

const LABEL: &str = "Zzz...";
const SCALE: i32 = 4;
const PAD_X: i32 = 12;
const PAD_Y: i32 = 12;
const MARGIN: i32 = 20;
const GLYPH_H: i32 = 7 * SCALE;
const BOX_W: i32 = LABEL.len() as i32 * 6 * SCALE + PAD_X * 2;
const BOX_H: i32 = GLYPH_H + PAD_Y * 2;

/// Pixels covered by the sleep badge, retained so the exact surface can be
/// restored after resume.
pub struct SleepOverlay {
    rect: Rect,
    saved: Vec<u16>,
}

impl SleepOverlay {
    /// Save the top-right region and draw the sleep badge over the current
    /// framebuffer. The caller is responsible for issuing a display update
    /// for `rect()` before suspending.
    pub fn show(fb: &mut Framebuffer) -> Self {
        let rect = Rect {
            x0: SCREEN_W - MARGIN - BOX_W,
            y0: MARGIN,
            x1: SCREEN_W - MARGIN - 1,
            y1: MARGIN + BOX_H - 1,
        };

        let mut saved = Vec::with_capacity((rect.w() * rect.h()) as usize);
        {
            let pixels = fb.pixels();
            for y in rect.y0..=rect.y1 {
                let start = (y * SCREEN_W + rect.x0) as usize;
                saved.extend_from_slice(&pixels[start..start + rect.w() as usize]);
            }
        }

        /* Sleep can be requested while app chrome has left a clip active. */
        let old_clip = fb.clip();
        fb.clear_clip();
        fb.fill_rect(rect.x0, rect.y0, rect.w(), rect.h(), WHITE);
        fb.text(rect.x0 + PAD_X, rect.y0 + PAD_Y, LABEL, SCALE, BLACK);
        fb.set_clip(old_clip.0, old_clip.1);

        Self { rect, saved }
    }

    pub fn rect(&self) -> Rect {
        self.rect
    }

    /// Restore the pixels covered by the badge exactly as they were.
    /// The caller is responsible for issuing the corresponding display update.
    pub fn restore(&self, fb: &mut Framebuffer) {
        let pixels = fb.pixels();
        let row_w = self.rect.w() as usize;
        for (row, y) in (self.rect.y0..=self.rect.y1).enumerate() {
            let dst = (y * SCREEN_W + self.rect.x0) as usize;
            let src = row * row_w;
            pixels[dst..dst + row_w].copy_from_slice(&self.saved[src..src + row_w]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fb::SCREEN_H;

    #[test]
    fn overlay_restores_pixels_and_clip_exactly() {
        let len = (SCREEN_W * SCREEN_H) as usize;
        let ptr = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                len * std::mem::size_of::<u16>(),
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_PRIVATE | libc::MAP_ANON,
                -1,
                0,
            )
        };
        assert_ne!(ptr, libc::MAP_FAILED);

        let mut fb = Framebuffer::from_raw(ptr.cast(), len);
        fb.pixels().fill(0x39E7);
        fb.set_clip(200, 400);
        let before = fb.pixels().to_vec();

        let overlay = SleepOverlay::show(&mut fb);
        assert_eq!(fb.clip(), (200, 400));
        assert_eq!(fb.pixels()[0], before[0]);
        assert_ne!(
            fb.pixels()[(overlay.rect.y0 * SCREEN_W + overlay.rect.x0) as usize],
            before[(overlay.rect.y0 * SCREEN_W + overlay.rect.x0) as usize]
        );

        overlay.restore(&mut fb);
        assert_eq!(fb.pixels(), before.as_slice());
    }
}
