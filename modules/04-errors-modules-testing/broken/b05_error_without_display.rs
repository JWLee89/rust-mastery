// Make it compile: `std::error::Error` has supertraits `Debug + Display`.
//
// Run: rustc --edition 2024 --crate-type lib broken/b05_error_without_display.rs
// Expected error: E0277 "`ParseError` doesn't implement `std::fmt::Display`"
// Fix: implement Display by hand (lowercase message, no trailing punctuation).

#[derive(Debug)]
pub enum ParseError {
    Empty,
    TooLong { len: usize, max: usize },
}

impl std::error::Error for ParseError {}
