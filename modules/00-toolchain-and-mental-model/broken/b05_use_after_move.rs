//! broken/b05 — "borrow of moved value"  (expected error: E0382)
//!
//! Task: make it compile in TWO different ways and decide which is better:
//!   (a) `.clone()` (what the compiler suggests — costs a heap allocation), and
//!   (b) borrow instead of move: change `shout` to take `&str` (zero-cost).
//!
//!     rustc --edition 2024 --crate-type lib broken/b05_use_after_move.rs
//!
//! Lesson: this error comes from the BORROW CHECKER, which runs on MIR — after type
//! checking succeeded. Module 02 is entirely about this.

pub fn shout(s: String) -> String {
    s.to_uppercase()
}

pub fn greet_twice() -> String {
    let name = String::from("ferris");
    let loud = shout(name);
    format!("{name} / {loud}")
}
