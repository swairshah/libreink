//! Which app is embedding these crates.
//!
//! The extracted modules keep per-app knobs (`{PREFIX}_TOUCH_FLIP`, ...)
//! and prefix their log lines (`{name}: ...`); an `AppId` carries those two
//! strings so the same code serves every app. Construct one per app and
//! pass it where the constructors ask for it.

#[derive(Clone, Copy)]
pub struct AppId {
    /// Log-line tag, e.g. "paper".
    pub name: &'static str,
    /// Env-var prefix, e.g. "PAPER" (for `PAPER_TOUCH_FLIP` etc.).
    pub env_prefix: &'static str,
}

impl AppId {
    /// Read `{env_prefix}_{key}` from the environment.
    pub fn env(&self, key: &str) -> Option<String> {
        std::env::var(self.env_name(key)).ok()
    }

    /// The full name of a per-app env var: `{env_prefix}_{key}` — for the
    /// places that SET one (e.g. handing a socket path to a child process).
    pub fn env_name(&self, key: &str) -> String {
        format!("{}_{}", self.env_prefix, key)
    }
}

use std::sync::atomic::AtomicBool;
use std::sync::Once;

static SHUTDOWN: AtomicBool = AtomicBool::new(false);
static INSTALL: Once = Once::new();

extern "C" fn on_signal(_: libc::c_int) {
    SHUTDOWN.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// The polite-exit flag: SIGINT/SIGTERM set it instead of killing the
/// process, so the main loop can finish cleanly — which matters most in
/// takeover mode, where a clean exit is what lets the launch script
/// restore xochitl. Handlers are installed on first call (idempotent),
/// deliberately WITHOUT SA_RESTART: a blocking poll() returns EINTR when
/// the signal lands, so the loop observes the flag immediately.
///
/// Loop shape: `while !shutdown_flag().load(Ordering::Relaxed) { ... }`
pub fn shutdown_flag() -> &'static AtomicBool {
    INSTALL.call_once(|| unsafe {
        let mut sa: libc::sigaction = std::mem::zeroed();
        sa.sa_sigaction = on_signal as *const () as usize; /* no SA_RESTART */
        libc::sigaction(libc::SIGTERM, &sa, std::ptr::null_mut());
        libc::sigaction(libc::SIGINT, &sa, std::ptr::null_mut());
    });
    &SHUTDOWN
}
