//! libreink-core: the pixel substrate for reMarkable e-ink apps.
//!
//! The shared RGB565 framebuffer model (`fb`), drawing primitives with
//! vertical clipping (`draw`), the 5x7 bitmap chrome font (`font`), and a
//! dependency-free PNG encoder (`png`) / decoder (`png_dec`).
//!
//! Extracted from the Paper / notebook / reader apps; display backends,
//! input, ink models, and the SVG renderer live in the sibling libreink-*
//! crates.

pub mod app;
pub mod draw;
pub mod event;
pub mod geom;
pub mod fb;
pub mod flush;
pub mod font;
pub mod png;
pub mod png_dec;
pub mod sleep;
pub mod toolbar;
