//! Input-event vocabulary shared by the input and display crates.
//!
//! `Phase` began life in the qtfb protocol module (AppLoad forwards finger
//! and pen events over the qtfb socket) but the raw touch reader speaks the
//! same shape, so it lives here where both can reach it without the input
//! crate depending on the display crate.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    Press,
    Move,
    Release,
}
