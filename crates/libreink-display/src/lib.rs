//! libreink-display: putting pixels on a reMarkable 2 panel.
//!
//! Two backends behind one `display::Display` type, selected at runtime:
//!
//!   - windowed: an AppLoad app inside xochitl, speaking the qtfb protocol
//!     (`qtfb`) — pixels via shared memory, input events and refresh modes
//!     over the socket;
//!   - takeover: xochitl stopped, a plain client of timower/rM2-stuff's
//!     rm2fb server (`rm2fb`) — per-update waveform choice (DU ink, GL16
//!     text, partial GC16 page turns with a pinned room-temperature LUT,
//!     full GL16 for smooth print rendering).
//!
//! The `display::Wave` enum is the waveform vocabulary apps speak; the
//! backends translate it to whatever their engine offers.
//!
//! # Waveform cheat sheet
//!
//! - [`Wave::Ink`]: near-binary DU with the priority flag — lowest
//!   latency, for live pen strokes and chrome.
//! - [`Wave::Text`]: flash-free 16-level GL16 — antialiased text on an
//!   already-white area.
//! - [`Wave::Page`]: partial GC16 pinned to a room-temperature LUT (the
//!   fix for washed-out grays) — the stock-quality notebook page turn:
//!   clears old content completely without flashing.
//! - [`Wave::Print`]: full-frame GL16 for PDF pages, where a partial pass
//!   would speckle the antialiased print.
//!
//! Ghosting accumulates over partial updates; clear it occasionally with
//! [`Display::full_refresh`] (the classic e-reader blink).
//!
//! [`Wave::Ink`]: display::Wave::Ink
//! [`Wave::Text`]: display::Wave::Text
//! [`Wave::Page`]: display::Wave::Page
//! [`Wave::Print`]: display::Wave::Print
//! [`Display::full_refresh`]: display::Display::full_refresh

pub mod display;
pub mod qtfb;
pub mod rm2fb;
