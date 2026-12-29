//! b06 — E0308: `else` clause of `let...else` does not diverge
//! The `else` block of a let-else must never finish normally: it has type `!`
//! (return, break, continue, panic!). Fix it so missing/invalid input yields `None`.
//! Run: rustc --edition 2024 --crate-type lib broken/b06_let_else_must_diverge.rs

pub fn parse_port(s: &str) -> Option<u16> {
    let Some(rest) = s.strip_prefix("port=") else {
        None
    };
    rest.parse().ok()
}
