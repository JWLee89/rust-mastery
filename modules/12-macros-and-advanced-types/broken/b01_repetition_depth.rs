// Make it compile: a macro that builds a Vec of (name, value) pairs from `name = value` items.
// Run: rustc --edition 2024 --crate-type lib broken/b01_repetition_depth.rs
// Expected error: "variable 'v' is still repeating at this depth"
// Goal: fix the *transcriber* so every metavariable is used inside a repetition of the same
// depth it was captured at. Do not change the matcher or the test.

macro_rules! pairs {
    ($($k:ident = $v:expr),* $(,)?) => {
        vec![$((stringify!($k), $v)),*]
            .into_iter()
            .map(|(k, _)| (k, $v))
            .collect::<Vec<(&str, i32)>>()
    };
}

pub fn demo() -> Vec<(&'static str, i32)> {
    pairs!(a = 1, b = 2 + 3)
}
