// Make it compile: print a list of tags as "a, b, c".
// Run: rustc --edition 2024 --crate-type lib broken/b03_orphan_rule.rs
// Expected error: E0117 (only traits defined in the current crate can be implemented for types
// defined outside of the crate)
// Goal: keep using `Display` (so `to_string()` and `{}` work). You may not change std, so change
// the type: which pattern lets you implement a foreign trait for "a Vec"?

use std::fmt;

impl fmt::Display for Vec<String> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.join(", "))
    }
}

pub fn render(tags: Vec<String>) -> String {
    tags.to_string()
}
