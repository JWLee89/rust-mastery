//! broken/b03 — "`Celsius` doesn't implement `std::fmt::Display`"  (expected error: E0277)
//!
//! Task: fix it TWO ways (keep both in your notes):
//!   (a) the quick debugging fix the compiler suggests (`{:?}` + a derive), and
//!   (b) the user-facing fix: `impl std::fmt::Display for Celsius` printing e.g. "21.5°C".
//!
//!     rustc --edition 2024 --crate-type lib broken/b03_missing_display.rs
//!
//! Lesson: `{}` requires the `Display` trait, `{:?}` requires `Debug`. Formatting is
//! checked at compile time — a type that can't be printed is a type error, not a crash.

pub struct Celsius(pub f64);

pub fn describe(t: Celsius) -> String {
    format!("It is {} outside", t)
}
