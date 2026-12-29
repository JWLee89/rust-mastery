// Make it compile: a helper macro used by a function.
// Run: rustc --edition 2024 --crate-type lib broken/b03_textual_order.rs
// Expected error: "cannot find macro `double` in this scope"
// Goal: fix it WITHOUT #[macro_export]. Know the rule: macro_rules! macros are textually scoped:
// they exist only *after* their definition in the source order (and in child modules declared later).

pub fn eight() -> i32 {
    double!(4)
}

macro_rules! double {
    ($e:expr) => {
        2 * $e
    };
}
