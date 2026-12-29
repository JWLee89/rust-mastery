//! b06 — taking a reference to a field of a `repr(packed)` struct (E0793)
//!
//! Task: make `checksum` compile without changing `Wire` (its layout must stay 7 bytes).
//! Run:  rustc --edition 2024 --crate-type lib broken/b06_packed_field_ref.rs
//!
//! Hint 1: In a packed struct, `len` may sit at an odd address. A `&u32` must always be
//!         4-aligned, so creating one there is UB, even if you never read through it.
//! Hint 2: Copy the field out by value (`{ w.len }` or `let len = w.len;`), or use
//!         `(&raw const w.len).read_unaligned()`.

#[repr(C, packed)]
pub struct Wire {
    pub tag: u8,
    pub len: u32,
    pub kind: u16,
}

fn add_ref(acc: u32, x: &u32) -> u32 {
    acc.wrapping_add(*x)
}

pub fn checksum(w: &Wire) -> u32 {
    let len_ref = &w.len;
    add_ref(u32::from(w.tag), len_ref)
}
