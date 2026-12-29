// Make it compile: you can't implement a foreign trait for a foreign type (the orphan rule).
//
// Run: rustc --edition 2024 --crate-type lib broken/b07_orphan_display.rs
// Expected error: E0117 "only traits defined in the current crate can be implemented for types
//                 defined outside of the crate"
//
// `Display` is from std and `Vec<String>` is from std. Fix it with a newtype you own, and give the
// newtype the conversions a user would expect (`From<Vec<String>>`, `Deref`? think about it: see
// the README section on Deref polymorphism before reaching for `Deref`).

use std::fmt;

impl fmt::Display for Vec<String> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}]", self.join(", "))
    }
}

pub fn show(tags: Vec<String>) -> String {
    tags.to_string()
}
