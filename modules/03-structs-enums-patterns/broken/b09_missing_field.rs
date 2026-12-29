//! b09 — E0063: missing structure fields in initializer
//! Struct literals must initialise *every* field. Fix `quiet` using struct
//! update syntax so it stays correct when fields are added to `Config` later.
//! Run: rustc --edition 2024 --crate-type lib broken/b09_missing_field.rs
//! Hint: `Config { verbose: false, ..Default::default() }` needs a `Default` impl.

pub struct Config {
    pub name: String,
    pub verbose: bool,
    pub retries: u32,
    pub timeout_ms: u64,
}

pub fn quiet() -> Config {
    Config {
        verbose: false,
        retries: 3,
    }
}
