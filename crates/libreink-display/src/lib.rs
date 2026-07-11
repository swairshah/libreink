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

pub mod display;
pub mod qtfb;
pub mod rm2fb;
