//! b06 — you added a command variant; the compiler finds every place to update (E0004)
//!
//! Task: make this compile by handling the new `Incr` variant properly (not with `_ =>`).
//! Run:  rustc --edition 2024 --crate-type lib broken/b06_non_exhaustive_command.rs
//!
//! Hint 1: This error is a feature: exhaustive matching turns "forgot to handle the new
//!         case" from a production bug into a compile error.
//! Hint 2: A wildcard arm would silence it, and would also silence the NEXT new variant.

use std::collections::HashMap;

pub enum Command {
    Get(String),
    Set(String, i64),
    Incr(String), // newly added
}

pub fn execute(db: &mut HashMap<String, i64>, cmd: Command) -> Option<i64> {
    match cmd {
        Command::Get(k) => db.get(&k).copied(),
        Command::Set(k, v) => {
            db.insert(k, v);
            None
        }
    }
}
