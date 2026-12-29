//! b11 — reading a union field requires `unsafe` (E0133)
//!
//! Task: make `as_bits` compile. Then decide: is this function sound for *every* input?
//! Rewrite it with no `unsafe` at all.
//! Run:  rustc --edition 2024 --crate-type lib broken/b11_union_field_read.rs
//!
//! Hint 1: The compiler doesn't track which field of a union was last written, so every
//!         read is a potential type pun.
//! Hint 2: Every bit pattern is a valid `u32`, so reading `bits` after writing `float` is
//!         fine. Reading a `bool` field after writing `3u8` would be UB. std already
//!         offers the safe version: `f32::to_bits`.

#[repr(C)]
pub union FloatBits {
    pub float: f32,
    pub bits: u32,
}

pub fn as_bits(x: f32) -> u32 {
    let u = FloatBits { float: x };
    u.bits
}
