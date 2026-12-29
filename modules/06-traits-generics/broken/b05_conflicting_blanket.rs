// Make it compile: every Debug type gets a `describe()`, but integers want a nicer one.
// Run: rustc --edition 2024 --crate-type lib broken/b05_conflicting_blanket.rs
// Expected error: E0119 (conflicting implementations of trait `Describe` for type `i32`)
// Goal: keep the blanket impl. Find a design where `5_i32` can get custom text. (Stable Rust has
// no specialization; think newtype, or a different trait split.)

use std::fmt::Debug;

pub trait Describe {
    fn describe(&self) -> String;
}

impl<T: Debug> Describe for T {
    fn describe(&self) -> String {
        format!("<{self:?}>")
    }
}

impl Describe for i32 {
    fn describe(&self) -> String {
        format!("the integer {self}")
    }
}
