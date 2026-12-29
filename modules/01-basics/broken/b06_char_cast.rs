// Make it compile (E0604). Not every u32 is a valid `char`, so `as` is not allowed here.
// Return '?' for invalid code points.
// Run: rustc --edition 2024 --crate-type lib broken/b06_char_cast.rs

pub fn code_point_to_char(cp: u32) -> char {
    cp as char
}
