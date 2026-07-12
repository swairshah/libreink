//! libreink-input: raw input devices for reMarkable takeover apps.
//!
//! When xochitl is stopped (full takeover) nobody forwards input, so apps
//! read /dev/input themselves: the cyttsp5 multitouch panel (`touch`), the
//! Wacom digitizer at hardware rate with real pressure (`pen`), and the
//! grabbed power button plus suspend/wake helpers (`power`).
//!
//! In windowed (AppLoad/qtfb) mode these devices belong to xochitl — apps
//! fall back to the input events on the qtfb socket (libreink-display).
//!
//! Constructors take a `libreink_core::app::AppId` for per-app env knobs
//! (`{PREFIX}_TOUCH_FLIP`) and log-line prefixes.

pub mod palm;
pub mod pen;
pub mod power;
pub mod touch;
