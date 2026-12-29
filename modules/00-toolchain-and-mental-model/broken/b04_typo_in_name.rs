//! broken/b04 — "cannot find value in this scope"  (expected error: E0425)
//!
//! Task: fix it. Notice the compiler's "a local variable with a similar name exists".
//!
//!     rustc --edition 2024 --crate-type lib broken/b04_typo_in_name.rs
//!
//! Lesson: name resolution happens early (on the AST, before type checking), so this
//! class of error is reported before any type or borrow errors in the same file.

pub fn fahrenheit_to_celsius(fahrenheit: f64) -> f64 {
    (farenheit - 32.0) * 5.0 / 9.0
}
