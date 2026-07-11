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
        std::env::var(format!("{}_{}", self.env_prefix, key)).ok()
    }
}
