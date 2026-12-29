// Make it compile (E0308). One character is wrong. Explain in one sentence what that
// character does to the type of the function body.
// Run: rustc --edition 2024 --crate-type lib broken/b03_trailing_semicolon.rs

pub fn area(width: u32, height: u32) -> u32 {
    width * height
}
